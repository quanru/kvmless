# Local builds for kvmless 1.0.0

[简体中文](PACKAGES.zh-CN.md)

Version 1.0.0 is source-only. These files are generated locally. Use one installation method per computer. Build both ends from the same revision.

| Setup | Files | Instructions |
|---|---|---|
| Omarchy ↔ macOS | `kvmless-Linux-x86_64.tar.gz` and `kvmless-macOS-arm64.zip` | [Graphical pairing](FOLLOWKVM.md) |
| Omarchy → Mac over SSH | `kvmless-<commit>.tar.gz` | [Combined installer](QUICKSTART.md) |
| Windows ↔ macOS or Linux | `kvmless-Windows-x64.zip` and the matching receiver package | [Unverified](WINDOWS.md) |

The graphical and SSH receivers share the name kvmless.app. Do not run both. The Mac app is ad hoc signed and has not been notarized. The Windows executable has no release signature.
