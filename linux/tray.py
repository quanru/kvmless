"""Optional StatusNotifierItem for opening the paired device controls."""

from gi.repository import Gio, GLib

WATCHER = "org.kde.StatusNotifierWatcher"
ITEM = "org.kde.StatusNotifierItem"
PATH = "/StatusNotifierItem"
INFO = Gio.DBusNodeInfo.new_for_xml("""
<node>
  <interface name="org.kde.StatusNotifierItem">
    <property type="s" name="Category" access="read"/>
    <property type="s" name="Id" access="read"/>
    <property type="s" name="Title" access="read"/>
    <property type="s" name="Status" access="read"/>
    <property type="s" name="IconName" access="read"/>
    <property type="b" name="ItemIsMenu" access="read"/>
    <method name="Activate"><arg type="i"/><arg type="i"/></method>
    <method name="SecondaryActivate"><arg type="i"/><arg type="i"/></method>
    <method name="ContextMenu"><arg type="i"/><arg type="i"/></method>
  </interface>
</node>
""")


class Tray:
    def __init__(self, window, button):
        self.window = window
        self.button = button
        button.set_visible(False)
        self.owner = None
        self.bus = window.get_application().get_dbus_connection()
        if not self.bus:
            return
        self.registration = self.bus.register_object(
            PATH, INFO.interfaces[0], self.activate, self.get, None
        )
        self.watch = Gio.bus_watch_name_on_connection(
            self.bus,
            WATCHER,
            Gio.BusNameWatcherFlags.NONE,
            self.appeared,
            self.vanished,
        )

    def get(self, bus, sender, path, iface, prop):
        if prop == "ItemIsMenu":
            return GLib.Variant("b", False)
        return GLib.Variant(
            "s",
            dict(
                Category="ApplicationStatus",
                Id="kvmless",
                Title="kvmless",
                Status="Active",
                IconName="input-keyboard-symbolic",
            )[prop],
        )

    def activate(self, bus, sender, path, iface, method, args, invocation):
        self.window.present()
        invocation.return_value(None)

    def appeared(self, bus, name, owner):
        self.owner = owner
        bus.call(
            owner,
            "/StatusNotifierWatcher",
            WATCHER,
            "RegisterStatusNotifierItem",
            GLib.Variant("(s)", (PATH,)),
            None,
            Gio.DBusCallFlags.NONE,
            3000,
            None,
            self.ready,
            owner,
        )

    def ready(self, bus, result, owner):
        try:
            bus.call_finish(result)
        except GLib.Error:
            return
        if self.owner == owner:
            self.button.set_visible(True)

    def vanished(self, bus, name):
        self.owner = None
        self.button.set_visible(False)
        if not self.window.get_visible():
            self.window.present()

    def close(self):
        self.owner = None
        if self.bus:
            Gio.bus_unwatch_name(self.watch)
            self.bus.unregister_object(self.registration)
