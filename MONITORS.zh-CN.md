# 显示器兼容列表

更新于 2026-12-12。先查完整型号和接线方式。未列出的型号可以先做下方的只读校准。

- **摇杆切换**。手动切画面，Linux 连续两次读到同一输入源后，键鼠跟随。切到另一台电脑后，Linux 仍须能读到显示器。
- **快捷键切换**。在 Linux 触发 `switch-input`，服务读取当前输入并用 DDC/CI 写入另一输入，随后按稳定读数转移键鼠。需要显示器接受写入，两个方向都能正常出画面。默认不绑定快捷键。

## 本项目实测

| 型号 | 接线 | Linux 读取 VCP 0x60 | 摇杆跟随 | 主动切换和画面 | 建议 |
|---|---|---|---|---|---|
| 飞利浦 Philips 279C9（PHL 279C9） | Omarchy USB-C，Mac mini HDMI 1 | USB-C 报 0x02，HDMI 1 报 0x11 | 可用 | 当前设备切换不稳定，未确认双向可靠出画面 | 使用摇杆，保留手动恢复途径 |

这台 279C9 的本地配置用 `local_write = 0x3102` 请求回到 USB-C。它与读值不同，未验证为同型号的通用写法。不要把该值复制到其他设备。尚未确定问题来自固件、接线还是其他环节。

## 其他型号的公开记录

下表仅记录来源中的结果。kvmless 的 Windows 兼容性仍为**未验证**。第三方工具能切换画面，并不能证明本项目可以从 Linux 持续读取两路输入、双向切换并接管键鼠。每行的型号都链接到原始记录。

| 型号与来源 | 输入或场景 | 已有证据 | 在本项目中怎么选 |
|---|---|---|---|
| [BenQ RD320U](https://github.com/hikmetat/How-to-Documentation/blob/main/Monitor_Input_Switching_Setup_Guide.md) | HDMI 2 与 USB-C | Linux、Windows 各自用快捷键切向对方，测试中 HDMI 1 指令无明显效果 | 可优先验证这对接口，另测 Linux 切走后能否读回 |
| [BenQ PD3205U](https://www.sudo.is/docs/notes/cmds/) | HDMI 1 | 有 Linux 用 VCP 0x60 切入 HDMI 1 的记录 | 反向切换及两路读取待测 |
| [Dell UltraSharp U4021QW](https://github.com/SPDG/dell-monitor-tool) | Linux 独立 DDC 工具 | 作者报告已在该型号测试输入切换 | 先校准，再确认本项目的写入方式是否适用 |
| [Samsung Odyssey Neo G9 57″ G95NC](https://github.com/rockowitz/ddcutil/issues/397) | HDMI，涉及分屏场景 | 有 0x60 读值 0x11 的记录 | 单次读值不足以判定跟随或分屏切换可用 |
| [AOC AGON AG493UCX](https://github.com/rockowitz/ddcutil/issues/314) | HDMI 1、DP 1、USB-C | 有 HDMI 1 切到 DP 1 成功的报告，直接切 USB-C 遇到困难 | 分接口验证，USB-C 优先用摇杆 |
| [AOC Q27P1B](https://github.com/rockowitz/ddcutil/issues/385) | VGA、DVI、HDMI、DP | 报告称输入值映射特殊 | 按实际接线校准，避免套用通用码 |
| [AOC C24G2](https://github.com/rockowitz/ddcutil/issues/398) | 切入 DP | 有间歇性切换失败报告 | 优先验证摇杆跟随 |
| [Gigabyte M27Q](https://github.com/rockowitz/ddcutil/issues/421) | 写入 0x60 | 有电源控制可用但切换输入失败的报告 | 先测双侧读取，暂不预设快捷键 |
| [LG 29UM69G](https://github.com/rockowitz/ddcutil/issues/100) | DP、HDMI | 报告称标准 0x60 写入只闪屏，输入未变 | 先测摇杆跟随 |
| [LG 45GX950A-B](https://github.com/meer-cha/lg-input-switch) | Windows 专用工具 | 使用厂商命令 0xF4 和特殊地址 | 当前工程只写 0x60，未集成该方案 |

## 怎样验证自己的显示器

1. 打开显示器菜单中的 DDC/CI。保持两台电脑都输出画面。键鼠应始终连接 Linux，若显示器自带 USB KVM 会转移上行，请改接 Linux。
2. 在 Linux 解压目录执行 `./linux/kvmless check` 和 `./linux/kvmless calibrate`。多屏时两条命令都加 `--connector DP-2`，换成实际接口名。按提示用摇杆切到另一侧，等待约 12 秒再切回。这两条命令只读取显示器。
3. 确认两侧读数稳定且不同，并能回到原值。安装后再确认两侧画面、鼠标和键盘。若切走后失联，先检查线材、扩展坞和显示器选项。仅支持亮度调节或能列出 0x60 都不足以判定兼容，详见 [ddcutil 常见问题](https://www.ddcutil.com/faq/)。
4. 只有确认两个目标的写入码、保留摇杆或独立控制途径后，才考虑主动切换。不要遍历未知写入码。服务用 `remote` 写远端，用 `local_write` 或缺省的 `local` 写本地。若远端的读写码不同，当前配置不能分别指定。

## 选配快捷键

双端包通过 `./setup install` 安装且 Linux 服务运行后，在 Linux 端执行下面的命令会**真实切换显示器输入**。其他安装方式需替换为本项目实际安装的 lan-mouse 路径。

```bash
~/.local/share/omarchy-kvm/lan-mouse switch-input
```

验证成功后可将这条命令绑定到空闲组合键。例如使用传统 Hyprland 配置语法时，可在用户快捷键配置中加入以下一行。

```ini
bind = SUPER CTRL, F10, exec, ~/.local/share/omarchy-kvm/lan-mouse switch-input
```

命令成功只表示请求已经发给本地服务。每次切换至少间隔两秒，等画面和键鼠稳定后再操作。键鼠转发到 Mac 时，Linux 桌面可能收不到这个组合键。默认的 **左 Meta + 左 Alt + S** 用于释放键鼠并尝试回到本地，不能用它来回切换。若画面没有回来，用摇杆切回 Linux。遇到黑屏或读值异常，移除新增绑定。

## 补充实测记录

提交完整型号、固件版本、两端系统、接口与转接方式、两侧读值、已知写值、切走后 Linux 能否读取、双向出画面和键鼠跟随结果。注明测试次数及失败方向。请勿附带序列号、真实地址或密钥。
