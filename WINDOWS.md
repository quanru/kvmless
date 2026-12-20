# Windows x64 · Unverified

[简体中文](WINDOWS.zh-CN.md)

Windows → Mac and Windows → Linux have not been tested on Windows hardware. The following steps describe intended behavior. Use a trusted LAN and keep the keyboard and mouse on Windows.

1. Set the Mac graphical receiver to UDP 4243. Alternatively, use a Wayland Linux receiver with virtual keyboard, virtual pointer and layer-shell support. Install xkbcli when no keyboard is attached.
2. Start from the Windows monitor input. Run these commands in PowerShell with the receiver address.

```powershell
.\kvmless.exe check
.\kvmless.exe pair 192.0.2.10
.\kvmless.exe start
```

During pairing, switch away for 12 seconds and back. Add `--edge` to pair if DDC/CI reads fail. Verify the full Windows fingerprint on the Mac before accepting. On Linux use `./linux/kvmless receive` and enter the checked fingerprint before starting the sender. Ctrl+C ends the temporary receiver session.

For optional Mac features install the app in Applications and configure verified OpenSSH key login. Install media-control with Homebrew for pause. Use `.\kvmless.exe start --mac-user alex --speaker --pause --clipboard` with your account and only the flags you need. WASAPI loopback includes system sounds and may leave Windows audible. Pause and clipboard require monitor tracking. Clipboard text up to 256 KiB may include secrets.

Exit before backing up %LOCALAPPDATA%\kvmless privately and revoking the old pairing. Windows has no automatic login service. For cross-compilation install the x86_64-pc-windows-gnu Rust target and MinGW-w64 on Linux and run tools/bundle-windows.
