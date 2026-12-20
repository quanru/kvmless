---
name: kvmless-setup
description: Guide users through kvmless discovery, pairing, speaker sharing, media pause, clipboard settings and troubleshooting on Omarchy and Apple Silicon Macs. Windows remains unverified.
---

# Set up kvmless

Work from the selected package root. Check the actual platform and input direction. Keep keys, addresses and clipboard contents private.

1. Identify existing LAN Mouse services and preserve their configuration. Use `./linux/kvmless status` for wizard-managed pairings. Do not overlay another installation.
2. Read FOLLOWKVM.md or the Linux archive README.md. Check Wayland, user systemd, Python, GTK 4, PyGObject, Avahi, OpenSSL and the sender binary. The Mac needs a way to approve pairing locally.
3. Ask the user to click Allow discovery on the Mac. Run `./linux/kvmless discover` within three minutes. Check local network permissions and avahi-daemon if needed. The user must match the receiver ID and verify the entire sender fingerprint.
4. Run `./linux/kvmless` in the desktop session. Specify the actual connector with `gui --connector DP-2` if necessary. Prefer right-edge mode if DDC/CI cannot be read. Do not test input writes automatically.
5. Confirm the sender status and ask the user to test typing and movement both ways. Left Meta + Left Alt + S releases input. Unpair only when requested, then revoke the fingerprint on the Mac.
6. Explain speaker routing and clipboard exposure before enabling extras. The user grants each permission on the Mac. Use direct TLS by default. Never approve on the user's behalf or fall back to SSH automatically. Edge mode supports speakers only.

For the separate SSH installer read QUICKSTART.md and run `./setup doctor` with the specified host. Keep Windows testing guidance separate.
