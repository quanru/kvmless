# kvmless 1.0.0

English · [简体中文](README.zh-CN.md)

**Switch your monitor to another computer and take your keyboard and mouse with you.**

Connect both computers to one monitor. Plug your keyboard and mouse into the Linux computer. When you select the Mac input with the monitor joystick, kvmless reads the input over DDC/CI and forwards keystrokes and pointer movement over your LAN. Switch back to return control to Linux.

## Get started

1. [Build from source](FOLLOWKVM.md#build-from-source) on Omarchy x86_64 and Apple Silicon. Extract the [local build outputs](PACKAGES.md) on their respective computers.
2. Open kvmless on the Mac and select **Allow discovery**. On Linux, run `./linux/kvmless` from the extracted package.
3. Match the Mac ID, send a pairing request and verify the full Linux fingerprint on the Mac. Keep a local input device available for approval.
4. Switch to the Mac for about 12 seconds and back. Test typing and pointer movement in both positions.

**Left Meta + Left Alt + S** releases the keyboard and mouse. Keep the monitor joystick accessible. If the monitor cannot report its active input, use right-edge mode to move control independently of video.

## What you can share

| Setup | Controls | Additional features |
|---|---|---|
| Omarchy ↔ macOS | Linux → Mac | Mac speakers, pause on switch, two-way text clipboard |
| Windows ↔ macOS | Windows → Mac | Experimental SSH extras, **unverified** |
| Windows ↔ Linux | Windows → Linux | Keyboard and mouse only, **unverified** |

Video stays on the display cables. USB storage, webcams and microphones stay local. Both computers must be signed in. Only pair trusted computers. Clipboard sharing can expose passwords copied as plain text.

## Guides

- [Graphical pairing, permissions, removal and source builds](FOLLOWKVM.md)
- [Monitor compatibility and optional hotkeys](MONITORS.md)
- [Combined installer over SSH](QUICKSTART.md)
- [Windows testing guide](WINDOWS.md)
- [AI setup instructions](skills/kvmless-setup/SKILL.md)
- [Release notes](CHANGELOG.md)

## Development

Maintain one repository. Use English for code, comments, UI strings and documentation. Optional Simplified Chinese translations use the `.zh-CN.md` suffix. Keep personal settings, machine identifiers and pairing keys out of commits. See [Contributing](CONTRIBUTING.md), [Security](SECURITY.md) and [Third-party notices](THIRD_PARTY.md).

kvmless includes a modified copy of [LAN Mouse](https://github.com/feschber/lan-mouse) 0.11.0. The original upstream commit was not recorded. The integrated component retains its own version. See [LICENSE](LICENSE) and [upstream notices](lan-mouse/LICENSE) for GPL-3.0-or-later terms.
