"""Opt-in Bonjour discovery and certificate-pinned Linux sender installation."""

from dataclasses import dataclass
import argparse
import hashlib
from importlib.machinery import SourceFileLoader
from importlib.util import module_from_spec, spec_from_loader
import ipaddress
import os
from pathlib import Path
import re
import shutil
import subprocess as sp
import tempfile
import sys

HERE = Path(__file__).resolve().parent
ROOT = Path.home() / ".local/share/kvmless-pair"
SERVICE = "lan-mouse-omarchy.service"
UNIT = Path.home() / ".config/systemd/user" / SERVICE
BINARY = HERE / "lan-mouse"
if not BINARY.exists():
    BINARY = HERE.parent / "target/lan-mouse"
loader = SourceFileLoader("kvmless_monitor", str(HERE / "followkvm"))
monitor = module_from_spec(spec_from_loader(loader.name, loader))
loader.exec_module(monitor)


@dataclass(frozen=True)
class Receiver:
    name: str
    ip: str
    port: int
    fingerprint: str

    @property
    def identity(self):
        return self.fingerprint[:12].upper()


def parse_records(data):
    seen = {}
    for line in data.splitlines():
        fields = line.split(";", 9)
        if len(fields) != 10 or fields[0] != "=" or fields[2] != "IPv4":
            continue
        if fields[4:6] != ["_kvmless._udp", "local"]:
            continue
        match = re.fullmatch(r'"fp=([0-9a-fA-F]{64})"', fields[9].strip())
        if not match:
            continue
        try:
            ip = ipaddress.IPv4Address(fields[7])
            port = int(fields[8])
        except ValueError:
            continue
        if (
            not 1024 <= port <= 65535
            or ip.is_multicast
            or ip.is_unspecified
            or ip.is_loopback
            or ip.is_reserved
        ):
            continue
        # Avahi escapes individual UTF-8 bytes with decimal codes.
        name = re.sub(
            rb"\\(\d{3})",
            lambda m: bytes([int(m[1])]) if int(m[1]) <= 255 else b" ",
            fields[3].encode(),
        ).decode("utf-8", errors="replace")
        name = "".join(ch for ch in name if ch.isprintable())[:60].strip() or "Mac"
        fp = match[1].lower()
        seen.setdefault((fp, str(ip), port), Receiver(name, str(ip), port, fp))
    return sorted(seen.values(), key=lambda item: (item.name, item.ip))


def discover():
    if not shutil.which("avahi-browse"):
        raise ValueError("Install Avahi and start avahi-daemon, or use manual setup.")
    result = sp.run(
        ["avahi-browse", "-prtk", "_kvmless._udp"],
        timeout=10,
        capture_output=True,
        text=True,
        errors="replace",
    )
    if result.returncode:
        raise ValueError("Avahi unavailable. Check avahi-daemon.")
    return parse_records(result.stdout)


def system(*args):
    return sp.run(
        ["systemctl", "--user", *args], capture_output=True, timeout=25, check=True
    )


def preflight():
    if ROOT.exists() or ROOT.is_symlink():
        raise ValueError("A pairing exists. Review or remove it in the wizard.")
    if "XDG_RUNTIME_DIR" not in os.environ or not os.environ.get("WAYLAND_DISPLAY"):
        raise ValueError("Run from the Omarchy desktop.")
    if (Path(os.environ["XDG_RUNTIME_DIR"]) / "lan-mouse-socket.sock").exists():
        raise ValueError("Existing LAN Mouse session preserved.")
    if any(
        os.path.lexists(p)
        for p in (
            UNIT,
            str(UNIT) + ".d",
            Path.home() / ".config/lan-mouse",
            Path.home() / ".local/lib/lan-mouse",
            Path.home() / ".local/share/omarchy-kvm",
        )
    ):
        raise ValueError("Existing installation preserved. Use its original management tools.")
    if not BINARY.is_file() or not os.access(BINARY, os.X_OK):
        raise ValueError("Use the Linux or combined package with lan-mouse.")
    if not shutil.which("openssl"):
        raise ValueError("Install OpenSSL.")
    system("is-active", "graphical-session.target")
    state = system("show", SERVICE, "--property=LoadState", "--value")
    if state.stdout.strip() != b"not-found":
        raise ValueError("A service with this name exists. Settings unchanged.")


def certificate(folder):
    key, crt = folder / "sender.pem", folder / "public.pem"
    sp.run(
        [
            "openssl",
            "req",
            "-x509",
            "-newkey",
            "ec",
            "-pkeyopt",
            "ec_paramgen_curve:P-256",
            "-nodes",
            "-subj",
            "/CN=kvmless",
            "-days",
            "3650",
            "-keyout",
            key,
            "-out",
            crt,
        ],
        check=True,
        capture_output=True,
        timeout=15,
    )
    der = sp.check_output(["openssl", "x509", "-in", crt, "-outform", "DER"], timeout=5)
    key.write_text(
        key.read_text().replace("PRIVATE KEY", "PRIVATE_KEY") + crt.read_text()
    )
    key.chmod(0o400)
    crt.unlink()
    return hashlib.sha256(der).hexdigest()


def probe(folder, peer):
    env = dict(os.environ, KVMLESS_RECEIVER_SHA256=peer.fingerprint)
    return (
        sp.run(
            [
                BINARY,
                "--config",
                folder / "probe.toml",
                "--cert-path",
                folder / "sender.pem",
                "pair-probe",
                f"{peer.ip}:{peer.port}",
            ],
            env=env,
            capture_output=True,
            timeout=9,
        ).returncode
        == 0
    )


def unit_text(peer, follow):
    text = (HERE / SERVICE).read_text()
    for prefix in ["%h/.config/lan-mouse/", "%h/.local/lib/lan-mouse/"]:
        text = text.replace(prefix, "%h/.local/share/kvmless-pair/")
    if not follow:
        text = re.sub(r"^Environment=LAN_MOUSE_MONITOR=.*\n", "", text, flags=re.M)
    return text.replace(
        "[Service]",
        "[Service]\nEnvironment=KVMLESS_RECEIVER_SHA256=" + peer.fingerprint,
    )


def owned():
    return (
        not ROOT.is_symlink()
        and ROOT.is_dir()
        and not UNIT.is_symlink()
        and UNIT.is_file()
        and (ROOT / "unit").is_file()
        and UNIT.samefile(ROOT / "unit")
    )


def remove():
    if not owned():
        raise ValueError("No managed service found. Existing settings preserved.")
    import extras

    extras.apply(sys.modules[__name__], "", set())
    system("disable", "--now", SERVICE)
    if not owned():
        raise ValueError("Service file changed. Check the installation.")
    UNIT.unlink()
    saved = Path(tempfile.mkdtemp(prefix="kvmless-backup-", dir=ROOT.parent))
    ROOT.rename(saved / "sender")
    system("daemon-reload")
    return saved


def install(folder, peer, display):
    preflight()
    ROOT.mkdir(parents=True, mode=0o700)
    try:
        shutil.copy2(BINARY, ROOT / "lan-mouse")
        shutil.copy2(folder / "sender.pem", ROOT / "omarchy-bridge.pem")
        config = (
            (HERE / "omarchy-bridge.toml").read_text().replace("192.0.2.10", peer.ip)
        )
        (ROOT / "omarchy-bridge.toml").write_text(
            config.replace("port = 4243", f"port = {peer.port}")
        )
        if display:
            name, local, remote = display
            if not re.fullmatch("[A-Za-z0-9-]+", name) or local == remote:
                raise ValueError("Monitor calibration failed.")
            (ROOT / "monitor.toml").write_text(
                f'connector = "{name}"\nclient = 0\nlocal = {local}\nremote = {remote}\n'
            )
        (ROOT / "unit").write_text(unit_text(peer, bool(display)))
        (ROOT / "device").write_text(peer.name + " · " + peer.identity)
        UNIT.parent.mkdir(parents=True, exist_ok=True)
        os.link(ROOT / "unit", UNIT)
        system("daemon-reload")
        system("enable", "--now", SERVICE)
        system("is-active", SERVICE)
    except BaseException:
        if owned():
            remove()
        else:
            ROOT.rename(
                Path(tempfile.mkdtemp(prefix="kvmless-backup-", dir=ROOT.parent))
                / "sender"
            )
        raise


class Pairing:
    def __init__(self, peer, connector=None, edge=False):
        preflight()
        self.peer = peer
        self.display = None
        self.calibrated = None
        if not edge:
            if not shutil.which("ddcutil"):
                raise ValueError("Install ddcutil or use screen edge mode.")
            name, bus = monitor.connector(connector)
            self.display = name, bus, monitor.stable(bus, 10)
        self.tmp = tempfile.TemporaryDirectory(prefix="kvmless-pair-")
        self.folder = Path(self.tmp.name)
        self.fingerprint = certificate(self.folder)

    def request(self):
        # A first unauthorised handshake opens the receiver's consent dialog.
        return probe(self.folder, self.peer)

    def calibrate(self):
        if self.display:
            name, bus, local = self.display
            self.calibrated = name, local, monitor.calibrate(bus, local)

    def finish(self):
        if self.display and not self.calibrated:
            raise ValueError("Complete the monitor round trip.")
        if not self.request():
            raise ValueError(
                "Verification failed. Confirm pairing on the Mac and check the address and firewall."
            )
        install(self.folder, self.peer, self.calibrated)
        self.tmp.cleanup()


def main():
    parser = argparse.ArgumentParser(prog="kvmless")
    parser.add_argument(
        "action", choices=["discover", "pair", "gui", "unpair", "status"]
    )
    parser.add_argument("--id", help="Mac ID shown by discover")
    parser.add_argument("--connector")
    parser.add_argument("--edge", action="store_true")
    args = parser.parse_args()
    if args.action == "gui":
        from wizard import launch

        return launch(args.connector)
    if args.action == "status":
        if not owned():
            raise ValueError("No service managed by this wizard.")
        print((ROOT / "device").read_text())
        system("is-active", SERVICE)
        print("Sender running")
        return
    if args.action == "unpair":
        print("Service stopped. Private backup saved in", remove())
        return
    peers = discover()
    if args.action == "discover":
        for peer in peers:
            print(peer.identity, peer.name, peer.ip, peer.port)
        if not peers:
            print("No receivers found. Click Allow discovery on your Mac.")
        return
    matches = [p for p in peers if p.identity == str(args.id).upper()]
    if len(matches) != 1:
        raise ValueError("Run discover and specify one Mac with --id.")
    session = Pairing(matches[0], args.connector, args.edge)
    print("Linux SHA-256", session.fingerprint)
    if input("Verified the Mac ID? Send pairing request? [y/N] ").lower() != "y":
        return
    session.request()
    if session.display:
        print("Verify and approve the Linux fingerprint on the Mac.")
        session.calibrate()
    elif input("Verify and approve the Linux fingerprint on the Mac, return here and press Enter."):
        return
    session.finish()
    print("Paired.")


if __name__ == "__main__":
    try:
        main()
    except (ValueError, OSError, sp.SubprocessError, EOFError) as e:
        sys.exit(str(e))
