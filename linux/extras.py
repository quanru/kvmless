"""Optional user services for a paired graphical receiver."""

import direct
import os
from pathlib import Path
import re
import shutil
import subprocess as sp
import tempfile

APP = "/Applications/kvmless.app/Contents/MacOS"
FEATURES = {
    "speaker": (
        "audio/mac-speaker-bridge",
        "mac-mini-audio.service",
        ("pactl", "parec"),
        APP + "/kvmless-player",
    ),
    "pause": (
        "media/kvm-pause-media",
        "kvm-pause-media.service",
        ("busctl", "journalctl", "timeout"),
        "/opt/homebrew/bin/media-control",
    ),
    "clipboard": (
        "linux/followclip",
        "followclip.service",
        ("wl-paste", "wl-copy", "journalctl"),
        APP + "/followkvm-clipboard",
    ),
}
LABELS = {
    "speaker": "Mac speakers",
    "pause": "Pause media on switch",
    "clipboard": "Two-way text clipboard",
}
STRICT = "-oStrictHostKeyChecking=yes -oBatchMode=yes"


def guard(core):
    # Match the graphical receiver's certificate on every SSH connection, including reconnects.
    match = re.search(
        r"^Environment=KVMLESS_RECEIVER_SHA256=([a-f0-9]{64})$",
        core.UNIT.read_text(),
        re.M,
    )
    if not match:
        raise ValueError("Missing receiver fingerprint. Check pairing.")
    return (
        'fp=$(/usr/bin/openssl x509 -in "${XDG_CONFIG_HOME:-$HOME/.config}/lan-mouse/lan-mouse.pem" '
        "-outform DER 2>/dev/null | /usr/bin/shasum -a 256); "
        + 'test "${fp%% *}" = "'
        + match[1]
        + '" || exit 41; '
    )


def check(core, host, selected):
    if host and not re.fullmatch(
        r"(?:[A-Za-z0-9_][\w.-]*@)?[a-zA-Z0-9][a-zA-Z0-9._-]*", host, re.ASCII
    ):
        raise ValueError("Enter an SSH alias or user@host.")
    if selected - {"speaker"} and not (core.ROOT / "monitor.toml").is_file():
        raise ValueError("Pause and clipboard require monitor input tracking.")
    for name in selected:
        for program in (("ssh",) if host else ()) + FEATURES[name][2]:
            if not shutil.which(program):
                raise ValueError("Missing on Linux — " + program)
    if not host:
        try:
            mask, available = direct.capabilities(core.ROOT)
        except OSError:
            raise ValueError(
                "Open the latest Mac app, save Sharing permissions for this device and allow TCP connections."
            ) from None
        for name in selected:
            if not mask & direct.BITS[name]:
                raise ValueError("On the Mac, allow " + LABELS[name] + "。")
            if not available & direct.BITS[name]:
                if name == "pause":
                    raise ValueError("Install media-control on the Mac before enabling pause.")
                raise ValueError("Install the complete kvmless.app on your Mac.")
        return
    command = guard(core)
    for index, name in enumerate(FEATURES):
        if name in selected:
            command += f"test -x {FEATURES[name][3]} || exit {42 + index}; "
    try:
        result = sp.run(
            [
                "ssh",
                "-nT",
                *STRICT.split(),
                "-oConnectTimeout=5",
                host,
                command + "exit 0",
            ],
            capture_output=True,
            timeout=10,
        )
    except sp.TimeoutExpired:
        raise ValueError("SSH timed out. Check Remote Login.") from None
    messages = {
        41: "Certificate mismatch. Check the Mac and SSH account.",
        42: "Move the latest kvmless.app to Applications on the Mac.",
        43: "On the Mac, run brew install --formula media-control.",
        44: "Clipboard helper missing. Move the latest kvmless.app to Applications.",
    }
    if result.returncode:
        raise ValueError(
            messages.get(
                result.returncode, "Check the Mac SSH host key and configure key-based login."
            )
        )


def render(core, name, host):
    # Reuse the same retry and switch detection as the standalone services.
    source = (core.HERE.parent / FEATURES[name][0]).read_text()
    prefix = guard(core) if host else ""

    def replace(old, new):
        nonlocal source
        if source.count(old) != 1:
            raise ValueError("Service template mismatch. Use a complete matching package.")
        source = source.replace(old, new)

    if host:
        if name == "clipboard":
            replace("args.host,command", repr(host) + "," + repr(prefix) + "+command")
            replace("$HOME/.local/bin/followkvm-clipboard", FEATURES[name][3])
        else:
            replace(" mac-mini '", f" {STRICT} {host} '" + prefix)
            if name == "speaker":
                replace("~/.local/share/ser9-audio/player", FEATURES[name][3])
    elif name == "clipboard":
        start = source.index("    command=", source.index("def remote("))
        end = source.index("def mark", start)
        replace(
            source[start:end],
            """    if args.test or op=='clear': raise Skip
    return run([sys.executable,os.path.join(os.path.dirname(__file__),'direct.py'),op],data)

""",
        )
    elif name == "pause":
        start = source.index("    timeout 5 ssh")
        end = source.index("\n}", start)
        replace(
            source[start:end], '    timeout 6 python3 "$(dirname "$0")/direct.py" pause'
        )
    elif name == "speaker":
        start = source.index("    ssh -T")
        end = source.index(" || true)", start)
        replace(source[start:end], '    python3 "$(dirname "$0")/direct.py" speaker')
    if name == "speaker":
        # Restore the previous sink unless the user selected another one.
        replace(
            'pactl set-default-sink "$sink"',
            '''previous=$(pactl get-default-sink)
cleanup() {
  if [[ $(pactl get-default-sink) == "$sink" && $previous != "$sink" ]]; then
    pactl set-default-sink "$previous" || true
  fi
  pactl unload-module "$module" || true
}
trap cleanup EXIT
pactl set-default-sink "$sink"''',
        )
    return source


def unit(name):
    base = "%h/.local/share/kvmless-pair/" + name
    start = base + "/run"
    if name == "clipboard":
        start += " watch"
    elif (Path.home() / ".local/share/omarchy-node/gate.py").is_file():
        start = (
            f"/usr/bin/python3 %h/.local/share/omarchy-node/gate.py run --kind service --label kvmless-{name} --cwd %h -- "
            + start
        )
    deps = "After=lan-mouse-omarchy.service"
    if name == "speaker":
        deps = "After=pipewire-pulse.service wireplumber.service\nWants=pipewire-pulse.service wireplumber.service"
    return f"""[Unit]
Description=kvmless {name}
PartOf=graphical-session.target
After=graphical-session.target
{deps}

[Service]
ExecStart={start}
Restart={"on-failure" if name == "clipboard" else "always"}
RestartSec=5

[Install]
WantedBy=graphical-session.target
"""


def path(core, name):
    return core.UNIT.with_name("kvmless-" + name + ".service")


def settings(core):
    if not core.owned():
        raise ValueError("Only wizard-managed pairings are supported.")
    active = set()
    host = ""
    for name in FEATURES:
        folder = core.ROOT / name
        if not os.path.lexists(folder):
            continue
        dest = path(core, name)
        if (
            folder.is_symlink()
            or dest.is_symlink()
            or not dest.is_file()
            or not (folder / "unit").is_file()
            or not dest.samefile(folder / "unit")
        ):
            raise ValueError("Service files were replaced. No changes made.")
        active.add(name)
        saved = (folder / "host").read_text()
        if host and saved != host:
            raise ValueError("Services use different SSH accounts. Check settings.")
        host = saved
    return host, active


def available(core, name):
    dest = path(core, name)
    for service in (dest.name, FEATURES[name][1]):
        state = core.system("show", service, "--property=LoadState", "--value")
        if (
            state.stdout.strip() != b"not-found"
            or os.path.lexists(dest.with_name(service))
            or os.path.lexists(dest.with_name(service + ".d"))
        ):
            raise ValueError(LABELS[name] + " already has a service. Check the existing installation.")
    if name == "speaker":
        sinks = sp.check_output(["pactl", "list", "short", "sinks"], timeout=5)
        if b"mac_mini_speaker" in sinks.split():
            raise ValueError("Existing Mac audio output preserved.")


def apply(core, host, selected):
    old_host, old = settings(core)
    selected = set(selected)
    if selected - FEATURES.keys():
        raise ValueError("Unknown service.")
    if old and selected and old_host != host:
        raise ValueError("Turn off all extras before changing the connection or address.")
    added = selected - old
    removed = old - selected
    if not added and not removed:
        return
    if added:
        check(core, host, added)
        for name in added:
            available(core, name)
    with tempfile.TemporaryDirectory(dir=core.ROOT) as tmp:
        staging = Path(tmp)
        for name in added:
            folder = staging / name
            folder.mkdir()
            if not host:
                shutil.copy2(core.HERE / "direct.py", folder / "direct.py")
            (folder / "run").write_text(render(core, name, host))
            (folder / "run").chmod(0o700)
            (folder / "host").write_text(host)
            (folder / "unit").write_text(unit(name))
        linked = []
        stopped = []
        try:
            for name in added:
                dest = path(core, name)
                os.link(staging / name / "unit", dest)
                linked.append(name)
                (staging / name).rename(core.ROOT / name)
            if added:
                core.system("daemon-reload")
            for name in added:
                dest = path(core, name)
                core.system("enable", "--now", dest.name)
                core.system("is-active", dest.name)
            for name in removed:
                stopped.append(name)
                core.system("disable", "--now", path(core, name).name)
            for name in removed:
                dest = path(core, name)
                if dest.is_symlink() or not dest.samefile(core.ROOT / name / "unit"):
                    raise ValueError("Service files changed.")
                dest.unlink()
                (core.ROOT / name).rename(staging / name)
            if removed:
                core.system("daemon-reload")
        except BaseException:
            for name in linked:
                dest = path(core, name)
                folder = core.ROOT / name
                if not folder.exists():
                    folder = staging / name
                if not dest.is_symlink() and dest.samefile(folder / "unit"):
                    core.system("disable", "--now", dest.name)
                    dest.unlink()
                    if folder.parent == core.ROOT:
                        folder.rename(staging / name)
            for name in stopped:
                dest = path(core, name)
                if (staging / name).exists():
                    (staging / name).rename(core.ROOT / name)
                if not os.path.lexists(dest):
                    os.link(core.ROOT / name / "unit", dest)
            core.system("daemon-reload")
            for name in stopped:
                dest = path(core, name)
                if not dest.is_symlink() and dest.samefile(core.ROOT / name / "unit"):
                    core.system("enable", "--now", dest.name)
            raise
