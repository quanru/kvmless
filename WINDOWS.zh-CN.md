# kvmless · Windows 控制 Mac 或 Linux（未验证）

**Windows → Mac 和 Windows → Linux 均未验证。** 已完成 Windows x64 交叉编译和部分逻辑测试，尚未在 Windows 实机上运行。下文记录预期行为和试用步骤。

键鼠接 Windows，两台电脑各接显示器一个视频输入，保持登录并连接同一个可信局域网。Mac 端使用 Apple Silicon 图形版，Linux 端使用 Wayland 接收模式。

## 首次连接 Mac

1. Mac 解压 `kvmless-macOS-arm64.zip`，将 `kvmless.app` 放进「应用程序」并打开。在 LAN Mouse 界面把监听端口设为 **4243**，按提示允许辅助功能、本地网络和必要的输入监控。保留 Mac 自己的控制方式以便首次授权。已运行其他 LAN Mouse 实例时不要重复启动。
2. Windows 解压 `kvmless-Windows-x64.zip`，在有 `kvmless.exe` 的目录打开 PowerShell。以普通用户运行，示例地址换成 Mac 当前局域网 IP。启用显示器的 DDC/CI，将画面切到 Windows。

```powershell
.\kvmless.exe check
.\kvmless.exe pair 192.0.2.10
```

3. 看到切换提示后，用显示器摇杆切到 Mac，等约 12 秒，再切回 Windows。两次切换各限 60 秒。程序仅通过 Windows 显示器 API 读取 VCP 0x60，要求只有一台显示器，且两侧都能读到稳定、不同的值。它不写显示器设置。
4. 记下程序显示的 SHA-256 公开指纹。在 Windows 运行下面的命令并保持窗口打开。Mac 提示连接时，核对指纹完全一致后授权。首次授权时若连接未生效，切回 Windows 再切到 Mac。

```powershell
.\kvmless.exe start
```

两次连续读到 Mac 输入后，轻移鼠标触发键鼠转发。两次连续读到 Windows 输入或连续三次读取异常时，停止转发。**左 Win + 左 Alt + S** 可手动释放键鼠，画面仍需摇杆切回。若 Mac 不可达，先用摇杆切回 Windows。按 Ctrl+C 停止程序，重新登录后再执行 start。

## 无法读取输入源时

如果校准未通过且尚未创建配对资料，可改用右屏边缘模式。此模式无需 DDC/CI，不跟随摇杆。将鼠标移到 Windows 屏幕右边缘进入 Mac，按释放组合键返回。

```powershell
.\kvmless.exe pair 192.0.2.10 --edge
.\kvmless.exe start
```

## 可选的 Mac 扬声器、剪贴板和切换暂停

默认只转发键鼠。以下功能每次启动都需要显式开启，可单选或组合。先退出已有的 start 进程。

1. Mac 安装本版图形应用到 `/Applications/kvmless.app`，旧版没有内置播放器。打开「系统设置 → 通用 → 共享 → 远程登录」，仅授权自己的账户。使用暂停功能时，在 Apple Silicon Mac 安装 `brew install --formula media-control`。
2. Windows 需要 OpenSSH 客户端及已配置的密钥登录。以下命令中的 alex 换成 Mac 账户，地址必须与配对时相同。首次连接先核对主机指纹，第二条应无需输入密码。

```powershell
ssh alex@192.0.2.10 true
ssh -o BatchMode=yes -o StrictHostKeyChecking=yes alex@192.0.2.10 true
.\kvmless.exe start --mac-user alex --speaker --pause --clipboard
```

| 选项 | 预期行为（未验证） |
|---|---|
| `--speaker` | 使用 WASAPI 回环采集 Windows 默认多媒体播放设备的声音，经 SSH 转到 Mac 当前输出，包含系统提示音。Windows 本机仍可能同时出声。需要可用的播放设备，不能代替缺失的声卡驱动。换默认设备后重新启动 start。 |
| `--pause` | 切到 Mac 时尝试暂停 Windows 正在播放的系统媒体会话，切回时暂停 Mac 当前系统媒体。不会自动续播。未接入系统媒体控制的应用可能继续播放。 |
| `--clipboard` | 只在确认切换后传输离开端新复制的 UTF-8 文本，最大 256 KiB。首次启动仅建立基准。会覆盖目标剪贴板，可能被剪贴板历史记录保存。带有部分保密标记的数据会跳过，普通文本中的密码和验证码无法可靠识别。 |

音频使用 48 kHz 双声道，掉线后每 3 分钟重试，持续离线 1 小时后改为每 30 分钟。重启 start 可立即重试。边缘模式可以使用扬声器，暂停和剪贴板需要校准显示器。连续读取失败引发的键鼠回退不会触发暂停或文本传输。SSH 失败时保留键鼠功能。

## 首次连接 Linux

1. Linux 接收端使用支持虚拟键盘、虚拟指针和 layer-shell 的 Wayland 桌面，例如 Sway。使用最新 Linux x86_64 包。若接收机没有键盘，安装提供 `xkbcli` 的工具包，默认备用布局为 us，可设置 `XKB_DEFAULT_LAYOUT`。
2. Windows 运行 `.\kvmless.exe pair 192.0.2.20`，换成 Linux 地址。按提示把画面切到 Linux 再切回 Windows。也可加 `--edge` 跳过校准。已配对其他主机的用户先按下方说明备份旧配置。
3. Linux 在解压目录执行 `./linux/kvmless receive`。按提示核对并输入 Windows 显示的 SHA-256 公共指纹，只复制冒号分隔的指纹。使用可信局域网，允许来自该 Windows 电脑的 UDP 4243。若桌面已有 LAN Mouse 会话，请勿同时运行。
4. 在 Windows 执行 `.\kvmless.exe start`。Linux 仅在当前接收进程运行期间授权，Ctrl+C 退出。下次重新启动 receive 时再次核对指纹即可。此组合目前仅支持键鼠，Mac 选项不适用。

## 配置与限制

- 配对资料位于 `%LOCALAPPDATA%\kvmless`，其中 sender.pem 含私钥，请勿分享。重复配对会停止。更换模式时先退出，将该目录改名留作私有备份，移除 Mac 上的旧授权后重新配对。卸载时还需移除解压的程序。程序不安装系统服务。
- 显示器换线、输入值变化后应重新校准。读取结果只能说明显示器报告的输入源，不能确认画面正常。键鼠上行必须留在 Windows。
- Windows 版当前提供键鼠发送和输入源检测。Windows 端尚未集成快捷键主动切画面和登录自启动。Windows 程序未做发行签名，Mac 应用为临时签名且未公证。
- 从源码构建可在带有 Rust 和 MinGW-w64 的 Linux 上安装 Rust 的 x86_64-pc-windows-gnu 目标，运行 `tools/bundle-windows`。内含修改过的 LAN Mouse，许可见 LICENSE。
