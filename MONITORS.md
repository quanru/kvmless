# Monitor compatibility

[简体中文](MONITORS.zh-CN.md)

On the Philips 279C9, USB-C reported 0x02 and HDMI 1 reported 0x11. Joystick tracking worked. Software switching did not reliably restore video in both directions. Keep a physical fallback.

Enable DDC/CI and run `./linux/kvmless check` on Linux. Use `./linux/kvmless calibrate` for a round trip. Ensure both readings remain stable and distinct when the Linux input is hidden. Use edge mode if reads fail.

## External reports

These models have not been verified with kvmless. A successful VCP 0x60 read does not guarantee switching support.

| Monitor | Report and test guidance |
|---|---|
| [BenQ RD320U](https://github.com/hikmetat/How-to-Documentation/blob/main/Monitor_Input_Switching_Setup_Guide.md) | HDMI 2 and USB-C switching reported. Check reads on both sides. |
| [BenQ PD3205U](https://www.sudo.is/docs/notes/cmds/) | HDMI 1 write reported. Test the return direction. |
| [Dell UltraSharp U4021QW](https://github.com/SPDG/dell-monitor-tool) | Independent DDC switching tool. Verify input mapping. |
| [Samsung Odyssey Neo G9 57″ G95NC](https://github.com/rockowitz/ddcutil/issues/397) | HDMI read reported. Split-screen behavior unknown. |
| [AOC AGON AG493UCX](https://github.com/rockowitz/ddcutil/issues/314) | HDMI 1 to DP 1 reported. USB-C switching problematic. |
| [AOC Q27P1B](https://github.com/rockowitz/ddcutil/issues/385) | Nonstandard input mapping. Calibrate each port. |
| [AOC C24G2](https://github.com/rockowitz/ddcutil/issues/398) | Intermittent DP switching. Prefer joystick tracking. |
| [Gigabyte M27Q](https://github.com/rockowitz/ddcutil/issues/421) | Power control works in a report where input switching failed. |
| [LG 29UM69G](https://github.com/rockowitz/ddcutil/issues/100) | Input write may only cause a flicker. |
| [LG 45GX950A-B](https://github.com/meer-cha/lg-input-switch) | Vendor command 0xF4 required by a separate tool. Not implemented here. |

## Optional shortcut

Only test writes if you have a manual way back. With the combined installer running, `~/.local/share/omarchy-kvm/lan-mouse switch-input` requests a real input change. Substitute the installed binary for other layouts. Verify both directions before binding a shortcut. Wait at least two seconds between requests.

```ini
bind = SUPER CTRL, F10, exec, ~/.local/share/omarchy-kvm/lan-mouse switch-input
```

A forwarded keyboard may not trigger Linux shortcuts. Left Meta + Left Alt + S releases input. Use the joystick if the picture does not return.

When reporting results, include the model, firmware, cables, operating systems, observed inputs and each direction tested. Omit serial numbers, addresses and secrets.
