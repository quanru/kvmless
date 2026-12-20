# kvmless 1.0.0 · Graphical setup

[简体中文](FOLLOWKVM.zh-CN.md)

## Before pairing

Use a trusted LAN and two signed-in desktops. Connect one monitor to both computers, with the keyboard and mouse attached to Linux. Keep a way to click on the Mac during setup. Preserve existing LAN Mouse or SSH installations and use their own tools to manage them.

- Linux x86_64 with Hyprland, systemd user services, Python 3.11+, GTK 4, PyGObject, OpenSSL and Avahi. Start avahi-daemon. Monitor tracking needs ddcutil, I²C read access and DDC/CI enabled in the display menu.
- Apple Silicon with macOS 15 or later. Extract kvmless.app into Applications. Verify its origin before opening. The app is ad hoc signed and has not been notarized. Allow Accessibility and Local Network access when prompted.
- Allow the receiver port on the trusted LAN. Input uses UDP and optional direct sharing uses TCP on the same port, normally 4242. Discovery uses Bonjour.

## Pair and test

1. Click **Allow discovery** on the Mac. Discovery stops after three minutes.
2. Run `./linux/kvmless` from the Linux package and select the matching Mac ID. For multiple monitors, use `./linux/kvmless gui --connector DP-2` with the actual connector.
3. Choose monitor tracking or the right screen edge. Edge mode moves input only. Click **Continue** and **Send request**.
4. Compare the entire Linux fingerprint on both screens before clicking **Confirm pairing**. For tracking, stay on the Mac for about 12 seconds and return to Linux. Each step allows 60 seconds. In edge mode click **Verify and enable** after returning.
5. Test typing and mouse movement. Press **Left Meta + Left Alt + S** to release input. Use the joystick if the picture does not return.

Linux starts the sender at login. Add the Mac app to Login Items. Reserve the Mac address in your router. If the IP, port or certificate changes, unpair and verify the new identity.

The CLI also supports `discover`, `pair --id DEVICE_ID`, `status` and `unpair`. For a read-only monitor test, run `./linux/kvmless check` or `./linux/kvmless calibrate`. See [monitor notes](MONITORS.md).

## Sharing settings

On the Mac, open **Sharing permissions** beside the paired device in Incoming Connections. Save only the permissions you need. On Linux open **Sharing settings**, select the corresponding options and save. All extras are off initially. Direct mode checks both pairing certificates and never falls back to SSH automatically.

| Option | Behavior |
|---|---|
| Mac speakers | Linux needs PipeWire Pulse support, pactl and parec. The Mac becomes the default output. If offline, select a local output. The microphone stays local. |
| Pause media | Requires tracking, MPRIS on Linux and `brew install --formula media-control` on the Mac. Supported players pause when you leave and stay paused when you return. |
| Two-way text | Requires tracking and wl-clipboard. Switching replaces the destination clipboard with newly copied UTF-8 text up to 256 KiB. Clipboard history may retain passwords and other sensitive text. |

Existing SSH users can select **Use existing SSH setup** and enter an alias or user@host. Verify the SSH host key and configure key login first. SSH uses account permissions independently of direct permissions. Turn off all extras before changing transport.

Pausing input leaves extras running. Disable extras by clearing the boxes and saving. **Unpair** stops managed services and saves a private backup containing the key. Revoke the device separately on the Mac. Closing the window exits the tray and leaves services running.

## Build from source

Use Rust 1.96 or a compatible stable toolchain. On Linux install a C toolchain, pkg-config and Wayland development libraries. From the repository root run the following.

```sh
CARGO_TARGET_DIR="$PWD/target/linux" cargo build --manifest-path lan-mouse/Cargo.toml --locked --bin lan-mouse --no-default-features --features layer_shell_capture,wlroots_emulation
tools/bundle-linux
```

Extract the resulting Linux archive from target/dist. On Apple Silicon install Xcode Command Line Tools, Rust and Homebrew. Run `brew install gtk4 libadwaita librsvg pkg-config`. From the same source revision in a clean directory, build the app and its icons locally.

```sh
cargo build --manifest-path lan-mouse/Cargo.toml --locked --bin lan-mouse --no-default-features --features gtk
macos/package
```

For manual setup use `./linux/kvmless install --mac 192.0.2.10` with your actual address and Mac port 4243. Stop that installation with `systemctl --user disable --now lan-mouse-omarchy.service`. Manual SSH clipboard setup uses macos/install-clipboard.command on the Mac and `./linux/install-clipboard mac-mini` on Linux with your verified alias. Do not mix manual and wizard services.
