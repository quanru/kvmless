"""GTK front end for the same pairing actions available to CLI and AI clients."""

import subprocess
import threading
import sys

try:
    import gi

    gi.require_version("Gdk", "4.0")
    gi.require_version("Gtk", "4.0")
    from gi.repository import Gtk, Gdk, GLib, Pango
except (ImportError, ValueError):
    sys.exit("Install gtk4 and python-gobject or use ./linux/kvmless discover.")

import pairing as core
import extras
from tray import Tray

CSS = b"""
window {background:#10171e; color:#edf3f3;}
.brand {font-size:22px; font-weight:800; letter-spacing:-1px;}
h1, .heading {font-size:25px; font-weight:750;}
.hint {color:#abc0ca; font-size:14px;}
.accent {color:#7ae1c3; font-weight:650;}
.panel {background:#1d2a35; border:1px solid #30424f; border-radius:16px; padding:20px;}
entry {background:#111b25; color:#edf3f3; border:1px solid #506779; padding:7px 10px;}
button {background:#273944; color:#eef5f8; border:0; border-radius:10px; padding:11px 16px; font-weight:600;}
button:hover {background:#365363;}
button.primary {color:#092b24; background:#86ebc9;}
button.primary:hover {background:#a1f7da;}
button:disabled {opacity:0.55;}
button.danger {color:#ffada4;}
.id {font-family:monospace; color:#8befce; font-size:21px; letter-spacing:1px;}
.error {color:#ffb5a5;}
"""


def label(text, style=None):
    item = Gtk.Label(label=text, xalign=0, wrap=True)
    item.set_max_width_chars(44)
    if style:
        item.add_css_class(style)
    return item


class Wizard:
    def __init__(self, app, connector):
        self.connector = connector
        self.session = None
        self.busy = False
        self.window = Gtk.ApplicationWindow(application=app, title="kvmless")
        self.window.set_default_size(510, 510)
        self.window.connect("close-request", self.close)
        style = Gtk.CssProvider()
        style.load_from_data(CSS)
        Gtk.StyleContext.add_provider_for_display(
            Gdk.Display.get_default(), style, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION
        )
        scroll = Gtk.ScrolledWindow(hscrollbar_policy=Gtk.PolicyType.NEVER)
        self.window.set_child(scroll)
        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=18)
        for side in ("top", "bottom", "start", "end"):
            getattr(box, "set_margin_" + side)(28)
        scroll.set_child(box)
        top = Gtk.Box(spacing=12)
        top.append(label("kvmless", "brand"))
        self.stage = Gtk.Label(hexpand=True, xalign=1)
        self.stage.add_css_class("accent")
        top.append(self.stage)
        self.hide_button = Gtk.Button(label="Hide to tray")
        self.hide_button.connect("clicked", lambda _: self.window.hide())
        top.append(self.hide_button)
        self.tray = Tray(self.window, self.hide_button)
        box.append(top)
        self.heading = label("", "heading")
        box.append(self.heading)
        self.body = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=13)
        self.body.add_css_class("panel")
        box.append(self.body)
        self.status = label("", "hint")
        box.append(self.status)
        self.actions = Gtk.Box(spacing=10)
        box.append(self.actions)
        self.window.present()
        self.home()

    def close(self, *_):
        if self.busy:
            self.status.set_text("Please wait for this step to finish or time out.")
            return True
        self.tray.close()
        if self.session:
            self.session.tmp.cleanup()
        return False

    def page(self, step, title):
        options = title == "Sharing settings"
        self.window.set_default_size(510, 620 if options else 510)
        self.body.set_spacing(7 if options else 13)
        self.stage.set_text(step)
        self.heading.set_text(title)
        for box in (self.body, self.actions):
            while box.get_first_child():
                box.remove(box.get_first_child())
        self.status.set_text("")
        self.status.remove_css_class("error")

    def button(self, text, action, style=None, container=None):
        b = Gtk.Button(label=text, hexpand=True)
        if style:
            b.add_css_class(style)
        b.connect("clicked", lambda _: action())
        (container or self.actions).append(b)
        return b

    def task(self, notice, work, done):
        if self.busy:
            return
        self.busy = True
        self.actions.set_sensitive(False)
        self.body.set_sensitive(False)
        self.status.remove_css_class("error")
        self.status.set_text(notice)

        def finish(result, error):
            self.busy = False
            self.actions.set_sensitive(True)
            self.body.set_sensitive(True)
            if error:
                self.status.set_text(error)
                self.status.add_css_class("error")
            else:
                done(result)
            return False

        def worker():
            try:
                GLib.idle_add(finish, work(), None)
            except (OSError, ValueError, subprocess.SubprocessError) as exc:
                GLib.idle_add(finish, None, str(exc))
            except Exception:
                GLib.idle_add(finish, None, "Check dependencies and user services in a terminal.")

        threading.Thread(target=worker, daemon=True).start()

    def home(self):
        if self.session:
            self.session.tmp.cleanup()
            self.session = None
        if core.owned():
            self.manage()
            return
        self.page("01   /   03", "Choose a Mac")
        self.body.append(label("Searching your network…"))
        self.button("Scan again", self.home)
        self.task(
            "Click Allow discovery in kvmless on the Mac.", core.discover, self.devices
        )

    def devices(self, peers):
        self.page("01   /   03", "Choose a Mac")
        if not peers:
            self.body.append(label("No devices found", "accent"))
            self.body.append(
                label(
                    "Connect both computers to the same network. Click Allow discovery on the Mac to advertise for 3 minutes.",
                    "hint",
                )
            )
        for peer in peers:
            self.button(
                peer.name[:24] + "   ·   " + peer.identity,
                lambda p=peer: self.choose(p),
                container=self.body,
            )
        self.status.set_text(
            "Match the ID on your Mac. If it is missing, check Avahi."
        )
        self.button("Scan again", self.home, "primary" if not peers else None)

    def choose(self, peer):
        self.page("02   /   03", "Choose how to switch")
        self.body.append(label(peer.name))
        self.body.append(label(peer.identity, "id"))
        edge = Gtk.CheckButton(label="Switch at the right screen edge")
        self.body.append(edge)
        self.body.append(
            label(
                "By default, input follows the monitor joystick via DDC/CI. If input detection fails, use the right edge instead.",
                "hint",
            )
        )
        self.status.set_text("After pairing, you can share speakers and text or pause media.")
        self.button("Back", self.home)

        def prepare():
            use_edge = edge.get_active()
            self.task(
                "Checking this computer and preparing pairing…",
                lambda: core.Pairing(peer, self.connector, use_edge),
                self.ready,
            )

        self.button("Continue", prepare, "primary")

    def ready(self, session):
        self.session = session
        self.page("03   /   03", "Confirm on your Mac")
        self.body.append(label("Linux device ID", "hint"))
        self.body.append(label(session.fingerprint[:12].upper(), "id"))
        fp = label(
            ":".join(session.fingerprint[n : n + 2] for n in range(0, 64, 2)), "hint"
        )
        fp.set_selectable(True)
        fp.set_wrap_mode(Pango.WrapMode.CHAR)
        self.body.append(fp)
        self.body.append(
            label(
                "Match the fingerprint on your Mac and confirm. For extras, open Sharing permissions. Return after about 12 seconds."
            )
        )
        self.status.set_text("After verification the sender starts at login.")
        self.button("Cancel", self.home)
        self.next = self.button("Send request", self.send, "primary")

    def send(self):
        session = self.session

        def requested(_):
            self.next.set_label("Verify and enable")
            if session.display:
                self.task(
                    "Confirm on the Mac, wait about 12 seconds and return. Each step allows 60 seconds.",
                    session.calibrate,
                    lambda _: self.finish(),
                )
            else:
                self.status.set_text("Confirm on your Mac, then return and click Verify and enable.")

        if self.next.get_label() == "Verify and enable":
            if session.display and not session.calibrated:
                requested(None)
            else:
                self.finish()
        else:
            self.task("Sending request…", session.request, requested)

    def finish(self):
        self.task(
            "Verifying the Mac and starting the sender…",
            self.session.finish,
            lambda _: self.home(),
        )

    def manage(self):
        self.page("Paired", "Keyboard and mouse")
        self.body.append(label((core.ROOT / "device").read_text(), "accent"))
        self.body.append(
            label(
                "Follow monitor input"
                if (core.ROOT / "monitor.toml").exists()
                else "Right screen edge"
            )
        )
        self.body.append(
            label("Press Left Meta + Left Alt + S to release input. Use the monitor joystick to return to Linux.", "hint")
        )
        self.button("Sharing settings", self.open_options, "primary", container=self.body)
        self.button("Unpair", self.confirm_remove, "danger")

        def check():
            try:
                core.system("is-active", core.SERVICE)
            except subprocess.CalledProcessError:
                return False
            return True

        def result(active):
            self.status.set_text(
                "Sender running. Switch inputs to test it." if active else "Sender stopped."
            )
            verb = "stop" if active else "start"
            self.button(
                "Pause input" if active else "Resume input",
                lambda: self.task(
                    "Updating service…",
                    lambda: core.system(verb, core.SERVICE),
                    lambda _: self.manage(),
                ),
                "primary",
            )

        self.task("Checking service…", check, result)

    def open_options(self):
        def inspect():
            host, selected = extras.settings(core)
            failed = []
            for name in selected:
                try:
                    core.system("is-active", extras.path(core, name).name)
                except subprocess.CalledProcessError:
                    failed.append(extras.LABELS[name])
            return host, selected, failed

        self.task("Checking extras…", inspect, self.options)

    def options(self, state):
        host, selected, failed = state
        follow = (core.ROOT / "monitor.toml").is_file()
        self.page("Paired", "Sharing settings")
        legacy = Gtk.CheckButton(label="Use existing SSH setup", active=bool(host))
        legacy.set_sensitive(not selected)
        self.body.append(legacy)
        address = Gtk.Entry(text=host, placeholder_text="SSH alias or user@host")
        address.set_editable(not selected)
        address.set_visible(bool(host))
        self.body.append(address)
        choices = {}
        descriptions = {
            "speaker": "Route Linux audio to the Mac. The mic stays local.",
            "pause": "Pause when leaving a computer. Resume manually.",
            "clipboard": "Replaces clipboard text on switch. May include passwords.",
        }
        for name, title in extras.LABELS.items():
            toggle = Gtk.CheckButton(label=title, active=name in selected)
            toggle.set_sensitive(follow or name == "speaker" or name in selected)
            choices[name] = toggle
            self.body.append(toggle)
            self.body.append(label(descriptions[name], "hint"))

        def mode(*_):
            address.set_visible(legacy.get_active())
            note = (
                "Set up SSH key login first."
                if legacy.get_active()
                else "Direct mode. Open Sharing permissions on the Mac and allow the selected features."
            )
            if selected:
                note = (
                    "Using "
                    + ("SSH" if legacy.get_active() else "encrypted direct mode")
                    + ". Disable all extras to change connection."
                )
            if not follow:
                note = "Edge mode supports speakers only. " + note
            if failed:
                note = ", ".join(failed) + " service stopped. " + note
            self.status.set_text(note)

        legacy.connect("toggled", mode)
        mode()
        self.button("Back", self.manage)

        def save():
            wanted = {k for k, v in choices.items() if v.get_active()}
            target = address.get_text().strip() if legacy.get_active() else ""
            if legacy.get_active() and wanted and not target:
                self.status.set_text("Enter an SSH address.")
                return
            if wanted == selected:
                self.status.set_text("No changes.")
                return

            def saved(_):
                self.status.set_text(
                    "Saved. "
                    + (
                        "Reopen settings to check service status."
                        if wanted
                        else "All extras disabled."
                    )
                )
                address.set_editable(not wanted)
                legacy.set_sensitive(not wanted)
                selected.clear()
                selected.update(wanted)

            self.task(
                "Checking and applying settings…", lambda: extras.apply(core, target, wanted), saved
            )

        self.button("Save settings", save, "primary")

    def confirm_remove(self):
        self.page("Local settings", "Unpair this computer?")
        self.body.append(
            label(
                "This stops sharing and keeps a private backup. Remove the fingerprint separately on the Mac."
            )
        )
        self.button("Cancel", self.manage)
        self.button(
            "Stop and back up",
            lambda: self.task("Removing pairing…", core.remove, lambda _: self.home()),
            "danger",
        )


def launch(connector=None):
    app = Gtk.Application(application_id="local.kvmless.Wizard")

    def activate(app):
        if app.get_active_window():
            app.get_active_window().present()
        else:
            app.wizard = Wizard(app, connector)

    app.connect("activate", activate)
    return app.run([])
