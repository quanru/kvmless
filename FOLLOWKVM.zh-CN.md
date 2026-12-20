# kvmless 1.0.0 使用指南

一台显示器接两台已登录的电脑，摇杆选视频输入，Linux 上的 LAN Mouse 读取显示器并转发键鼠。示例使用 USB-C 连接 Omarchy，HDMI 连接 Mac。键鼠接 Linux，或接上行始终指向 Linux 的显示器。两台机器要保持运行并在可信局域网内。项目不转发 USB、磁盘或雷电设备。支持写入输入源的显示器可选配快捷键，详见[显示器兼容列表与验证步骤](MONITORS.zh-CN.md)。当前实测的飞利浦 279C9 推荐使用摇杆。

## Omarchy ↔ macOS 快速配对

键鼠从 Linux 发往 Mac。使用 Linux x86_64 包和 Mac arm64 图形包，同一局域网内无需 SSH。已有用户请保留原安装。快速配对默认只启用键鼠。配对后可在「Sharing settings」中选配外放、自动暂停与双向文本剪贴板。

1. Mac 解压后把 kvmless.app 放入「应用程序」，登录后打开并允许辅助功能和本地网络访问。安装包为临时签名，未经 Apple 公证，请核实来源。准备可在 Mac 上点击授权的鼠标。点「Allow discovery」，记下本机 ID。3 分钟后会停止广播，不影响已配对的连接。
2. Linux 需 Hyprland、systemd 用户会话、Python 3、python-gobject、gtk4、openssl、avahi 和运行中的 avahi-daemon。解压后在包根目录运行 `./linux/kvmless`，选择与 Mac ID 一致的设备。无需修改默认端口。摇杆模式需 ddcutil、DDC/CI 和 I²C 读取权限。多显示器可用 `./linux/kvmless gui --connector DP-2` 指定实际接口。无法读取时选右边缘模式，仅切换键鼠，画面仍需手动切换。
3. 选择「Continue」，记下 Linux 指纹，发送请求。切到 Mac 核对完整指纹，点「Confirm pairing」。摇杆模式在 Mac 停留约 12 秒再切回，每步限时 60 秒。边缘模式切回后点「Verify and enable」。验证通过后会安装 Linux 用户服务。试试移动鼠标、打字和切回，左 Meta + 左 Alt + S 可释放键鼠。
4. 重新打开向导可暂停、恢复或解除配对。支持 StatusNotifier 的桌面可点「收至托盘」，点击键盘图标恢复窗口。关闭窗口会退出托盘，键鼠服务继续运行。Linux 登录后自动启动服务，Mac 请将应用加入登录项。当前固定接收端 IPv4 地址和证书，建议在路由器保留地址。地址、端口或证书变化时，先解除再重新核对配对。解除会备份 Linux 配置和私钥，请妥善保管，并在 Mac 手动撤销原指纹。

终端可使用 `./linux/kvmless discover`、`./linux/kvmless pair --id <本机ID>`（可加 `--edge`）、`./linux/kvmless status` 和 `./linux/kvmless unpair`。若使用 Codex，可复制包内 `skills/kvmless-setup` 到 `~/.codex/skills/`，在新会话中输入「请用 $kvmless-setup 帮我配对」。

## 图形向导的Sharing settings

在 Linux 重新打开 `./linux/kvmless`，进入「Sharing settings」。已经用旧版图形向导配对的用户可以直接打开新版 Linux 包，无需重复配对。旧 SSH 双端版和手动安装版请继续用原方式管理。

**推荐使用加密直连。** 两端都需使用支持直连的新版。Mac 登录后运行 kvmless.app，Linux 和 Mac 连接同一可信局域网。不需要开启远程登录、配置 SSH 或输入地址。

1. 在 Mac 的 Incoming Connections 找到已核对指纹的设备，点击「Sharing permissions」，只勾选需要的功能并保存。三项默认关闭。授权剪贴板意味着对方可读写普通文本，包括未标记的密码，请只授权可信设备。
2. Linux 打开「Sharing settings」，保留「Use existing SSH setup」未勾选，选择对应功能并保存。若提示无法连接，请确认 Mac 权限、版本与防火墙。键鼠使用 UDP，附加功能使用同一端口号的 TCP。默认端口为 4242，以 Mac 实际监听设置为准。
3. 直连使用 TLS 1.3，双端按配对证书核对身份。Mac 上点「Sharing enabled」可逐项撤销授权。撤销设备会一并清除直连权限。Linux 取消勾选只停用本机服务，Mac 授权仍保留。撤销外放后如 Linux 无声，请在 Linux 关闭扬声器共享或改回本地输出。

**兼容已有 SSH 配置。** 已启用 SSH 服务的配对会保持原方式，切换前先全部关闭并保存。若选用 SSH，请将应用放入 `/Applications/kvmless.app`，在 Mac 开启远程登录，仅授权对应账号，核对 SSH 主机指纹并配置公钥登录。在 Linux 勾选「Use existing SSH setup」并填入 SSH 别名或用户名@主机名。SSH 按该账号权限运行，独立于 Mac 直连开关。直连失败不会自动切换到 SSH。

| 功能 | 依赖与行为 |
|---|---|
| Mac 扬声器 | Linux 需要 PipeWire 的 Pulse 兼容层、pactl 和 parec。Linux 默认输出切到 Mac 当前输出，Mac 离线时可能无声。前一小时每 3 分钟重试，之后每 30 分钟重试。关闭时尝试恢复原输出。麦克风仍在本机。 |
| 切换时暂停音视频 | 需要摇杆模式，Linux 使用 busctl 和 MPRIS，Mac 需 `brew install --formula media-control`。仅暂停支持媒体控制的播放器，切回不自动播放。 |
| 双向文本剪贴板 | 需要摇杆模式和 Linux 的 wl-clipboard。切屏时只传本轮新复制的 UTF-8 文本，最多 256 KiB。会替换对方剪贴板，普通文本里的密码也可能传过去。直接调用 Mac 应用内工具，无需再运行手动安装脚本。 |

保存后附加服务随 Linux 图形登录启动。暂停键鼠不会关闭这些服务。取消相应勾选并保存即可关闭，Mac 离线时也能关闭。更改连接方式或 SSH 地址前先全部关闭。解除配对会停用并移除向导创建的附加服务。服务运行仅代表本机进程已启动，请实测外放、切屏暂停和两端复制粘贴。

## Windows → Linux 键鼠接收（未验证）

此模式由 Windows 读取显示器。Linux 只需在支持虚拟键盘和指针的 Wayland 桌面执行 `./linux/kvmless receive`，核对并输入 Windows 发送端的公开指纹。没有本地键盘时需要 xkbcli 生成备用键盘布局。详细步骤见 [Windows 配对指南](WINDOWS.zh-CN.md)。以下校准和安装步骤供 Linux 控制 Mac 时使用。

## 手动安装前检查显示器

在 Omarchy 的 Linux x86_64 包解压目录运行。需要 Python 3、ddcutil、当前用户的 I²C 读权限、Hyprland、jq、systemd 和相应的 Wayland 运行库。显示器菜单应开启 DDC/CI。

```bash
./linux/kvmless check
./linux/kvmless calibrate
```

有多个接口时加 `--connector DP-2`，按实际名字替换。第一条只验证当前输入，第二条从 Linux 开始，提示后用摇杆切到 Mac，等约 12 秒，再切回 Linux。两侧必须分别得到连续两次一致的读数，返回值还要与原来相同。若未通过，不要继续安装。向导不会写入显示器。该检测只验证输入源可读性，无法判断面板有没有显示画面。

## 手动安装（与向导二选一）

1. Mac 为 Apple Silicon。将 ZIP 解压，将 kvmless.app 放入 /Applications，登录后打开。应用使用 LAN Mouse 界面，按系统提示允许辅助功能和本地网络访问，设置监听端口 4243。若已运行 LAN Mouse，勿同时启动第二个实例。包使用本地临时签名，未经 Apple 公证。遇到系统拦截时请先核对来源或用自己的证书构建。此版本使用普通 macOS 输入模拟，不含私人签名或 Pawgic 虚拟 HID。视频中用到的高级按键映射需要另行配置 HID 版本。普通版请保持默认鼠标设置。
2. Linux 执行以下命令，换成真实 Mac 地址。安装流程会再次要求切屏确认。已有 LAN Mouse 配置会拒绝安装。

```bash
./linux/kvmless install --mac 192.0.2.10
```

3. 在 Mac 核对 Linux 发送端的指纹后再授权。可在系统登录项中添加 kvmless。试着拨到 Mac，移动鼠标并输入几个字母，再拨回。按 Meta+Alt+S 可释放键鼠，同时会尝试请求本地视频输入，具体效果依显示器而定。保留摇杆用于恢复。新安装默认不开启剪贴板。
4. Linux 用 `systemctl --user disable --now lan-mouse-omarchy` 停止。检查日志用 `journalctl --user -u lan-mouse-omarchy -n 30`。不要因黑屏删除配对证书。

## 手动安装版的双向剪贴板

只传 UTF-8 纯文本，上限 256 KiB，不传文件、图片、空文本或带明显保密标记的数据。普通文本中的密码、验证码等可能没有标记，开启时请留意。切换会替换目标剪贴板，目标机器的剪贴板管理器也可能保存数据。没有实时持续镜像。

Mac 需要在可信网络上允许远程登录。将应用放入 /Applications 后在包内运行 `macos/install-clipboard.command`。Linux 需要 wl-clipboard、OpenSSH 和同一用户会话。先配置 SSH 别名 mac-mini，核实主机指纹和公钥登录。传输使用 SSH，脚本不会记录正文。

- 只手动传输可运行 `./linux/followclip push` 或 `./linux/followclip pull`。其他 SSH 别名用 `--host 名称`。
- 自动跟随用 `./linux/install-clipboard mac-mini`。该命令立即启用用户服务。首次启动只做基准。切换到 Mac 时发送本轮 Linux 新复制的文本，反向切换时读取 Mac 本轮新文本。Linux 以内容摘要判重，重复复制相同文本不会触发。读不到基准、远端离线或事件过期时跳过，未传的文本可手动补传。
- 暂停用 `systemctl --user stop followclip`，长期关闭用 `systemctl --user disable --now followclip`。恢复用 `systemctl --user enable --now followclip`。状态用 `journalctl --user -u followclip -n 10`。
- `tools/test-clipboard` 在独立 Sway 和 Mac 测试剪贴板中使用合成数据，需要已安装的 Mac 剪贴板助手。不会主动切换显示器。

## 构建与范围

基于 LAN Mouse 本地分支，GPL-3.0-or-later，详见 LICENSE。Linux 使用 Rust 1.96，在 lan-mouse 目录执行 `cargo build --locked --bin lan-mouse --no-default-features --features layer_shell_capture,wlroots_emulation`。将 target/debug/lan-mouse 复制到 linux/lan-mouse。Mac 使用 Apple Silicon 工具链和 Homebrew GTK4、libadwaita，以 `cargo build --locked --bin lan-mouse --no-default-features --features gtk` 构建。回到项目根目录，运行 `macos/package`，由源码生成图标。需要 Homebrew 的 librsvg 和 pkg-config。只在干净的工作目录打包。打包后检查共享库、签名和分发许可。1.0.0 只发布源码。
