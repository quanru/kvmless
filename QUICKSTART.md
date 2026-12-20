# Combined SSH installer

[简体中文](QUICKSTART.zh-CN.md)

For pairing without SSH use the [graphical packages](FOLLOWKVM.md). This alternative installs both sides from one archive on Omarchy x86_64. Keep existing installations separate.

1. Attach the keyboard and mouse to Linux. Enable monitor DDC/CI and allow I²C reads. Install ddcutil, OpenSSL, Python, OpenSSH and PipeWire Pulse tools.
2. Sign in on the Apple Silicon Mac running macOS 15+. Allow Remote Login for your account, verify the host key and configure key login. Allow UDP 4243 on the trusted LAN. Install media-control with Homebrew for pause support.
3. Extract the combined archive on Linux. Replace the example SSH target and run the following from the Linux input.

```sh
./setup doctor --mac alex@mac-mini.local
./setup install --mac alex@mac-mini.local
./setup status
```

Add `--input-only` to doctor and install to skip audio and pause. Follow the switch prompts. Stay on the Mac for about 12 seconds, return within 60 seconds and allow Accessibility and Local Network access. Test typing, playback and pause in both directions after login. Use Left Meta + Left Alt + S to release input.

Run `./setup uninstall` with the Mac online. Keep the backup private because it includes keys. If interrupted, reconnect and retry uninstall.

## Build

Run `portable/build-linux` on Linux and `portable/build-mac` on Apple Silicon from the same commit. Copy target/receiver-arm64.tar.gz to target/ on Linux. Run `tools/test-setup` and then `portable/bundle` from a clean checkout. Verify both binaries and the checksum before sharing.
