# 首次安装 kvmless

只想共享键鼠时，可改用 Linux 包和 Mac 图形包的[快速配对向导](FOLLOWKVM.zh-CN.md)，基础配对无需 SSH。配对后在 Mac 按设备授权，Linux 通过「Sharing settings」直连启用扬声器、自动暂停和双向剪贴板。使用 Codex 可将包内 `skills/kvmless-setup` 目录复制到 `~/.codex/skills/`，在新会话中输入「请用 $kvmless-setup 帮我检查环境并配对」。

同一台显示器接 Omarchy 和 Mac，键鼠接 Omarchy。用显示器摇杆选电脑，键鼠跟着走。完整版还会将 Linux 默认音频送到 Mac 当前输出设备，并在切换时尝试暂停离开那台电脑上的音视频。切回来不会自动播放。

这份指南用于带有 `target/lan-mouse` 和 `target/receiver-arm64.tar.gz` 的双端安装包。只需解压到 Linux。已有 kvmless、FollowKVM 或 LAN Mouse 用户请保留原安装，两个版本不能同时运行。需要图形界面或剪贴板可看[另一种安装方式](FOLLOWKVM.zh-CN.md)。

想用快捷键一键切换画面和键鼠，可先查[显示器兼容列表](MONITORS.zh-CN.md)。安装时默认用摇杆校准，快捷键需另行验证和绑定。

## 交给 AI 安装

在解压目录打开有终端权限的 AI，把下面这段发给它，替换 Mac 的 SSH 地址。

> 请先读 QUICKSTART.md 和 FOLLOWKVM.md，按新用户流程帮我安装完整版。Mac 的 SSH 地址是 alex@mac-mini.local。先运行 ./setup doctor，检查已有服务，保留我已有的配置。需要确认主机身份、切显示器或授予系统权限时告诉我。安装后检查双端状态，带我验证键鼠、扬声器和切换暂停。不要输出密钥。

## 安装前

- Linux 端使用 x86_64 Omarchy、Hyprland、systemd 用户会话和 glibc 2.39 以上。需要 Python 3.10+、OpenSSH、OpenSSL、ddcutil，完整版还需要 PipeWire 的 PulseAudio 接口及 pactl、parec。Arch 缺少工具时可运行 `sudo pacman -S --needed ddcutil openssh openssl python libpulse`。
- 显示器打开 DDC/CI，当前 Linux 用户能读对应 I²C 总线，切到 Mac 后仍能读到输入源。两台电脑均保持开机、登录桌面，使用可信局域网，Mac 允许来自这台 Linux 的 SSH 和 UDP 4243。建议为 Mac 保留固定局域网地址。
- Mac 使用 Apple Silicon、macOS 15 或更高版本。在系统设置的「通用 → 共享」开启「远程登录」，仅授权自己的账号。完整版要在 Mac 执行 `brew install --formula media-control`。只用键鼠可以跳过此项。
- 先在 Linux 配好 SSH 密钥登录。首次用 `ssh alex@mac-mini.local true` 核对主机指纹，再用 `ssh -o BatchMode=yes alex@mac-mini.local true` 确认无需交互。安装器不会配置密码或复制 SSH 私钥。

## 在 Linux 安装

以下示例中的地址可以换成 SSH 别名。以普通用户运行，开始时显示器应在 Linux 输入。

```bash
./setup doctor --mac alex@mac-mini.local
./setup install --mac alex@mac-mini.local
```

- 多台显示器加 `--connector DP-2`，按检测结果替换。仅键鼠模式给两条命令都加 `--input-only`。默认从 SSH 连接读取 Mac 地址，跳板机、端口转发等场景在 install 时加 `--ip 192.0.2.10`，换成实际可达的地址。
- 看见提示后，用摇杆切到 Mac，等约 12 秒后切回 Linux。两步各限 60 秒。读数不稳定时安装会停止。
- 在 Mac「隐私与安全性 → 辅助功能」允许 kvmless。点加号后可用 Command+Shift+G 定位 `~/.local/share/omarchy-kvm/kvmless.app`。按系统提示允许本地网络和所需的输入监控权限。此包使用本地临时签名，未经 Apple 公证。遇到拦截时先核实来源，也可以自行构建。无需关闭系统保护。
- 若授权后仍无法输入，在 Mac 终端运行 `launchctl kickstart -k gui/$(id -u)/local.omarchy.kvm.receiver`。本版本使用 macOS 系统输入模拟，不含虚拟 HID，部分特殊键可能有差异。

## 验收和恢复

1. 在 Linux 运行 `./setup status`。确认 Linux 服务为 active，Mac 为 running。完整版默认输出应为 mac_mini_speaker。服务运行状态不能证明人耳听到了声音。
2. 从 Linux 播放短视频，确认 Mac 出声。切到 Mac，检查 Linux 暂停，用文本编辑器试打字。播放 Mac 媒体再切回，检查 Mac 暂停。Linux 需播放器支持 MPRIS，Mac 需播放器接入系统媒体控制。切换异常时按左 Meta + 左 Alt + S 释放键鼠，用摇杆切回。
3. 重启后两端分别登录桌面，再检查状态并重复上述测试。Mac 由 LaunchAgent 启动，Linux 用用户服务。音频断线后每 3 分钟重试，连续离线 1 小时后每 30 分钟重试。想立即重连可在 Linux 运行 `systemctl --user restart mac-mini-audio.service`。Mac 离线期间可手动切回本地输出。
4. Mac 的地址改变时更新 Linux 的 `~/.local/share/omarchy-kvm/omarchy-bridge.toml` 中的 ips，并执行 `systemctl --user restart lan-mouse-omarchy.service`。SSH 别名也要指向新地址。

## 卸载

保持 Mac 在线，从解压目录运行 `./setup uninstall`。它按安装记录停用两端服务，尝试恢复之前的默认音频输出，并将配置、程序和配对资料移到各自的 `~/.local/share/kvm-backup.*` 私有目录。备份含私钥，请勿分享。网络中断时恢复连接再执行。SSH、系统权限和另装的依赖由用户自己管理。

## 从源码构建

只拿到 Git 源码时，在 Linux 用近期稳定版 Rust、C 编译工具、pkg-config 和 Wayland 开发库运行 `portable/build-linux`。在 Apple Silicon Mac 上用近期 Rust、Xcode 命令行工具从同一提交运行 `portable/build-mac`，把生成的 `target/receiver-arm64.tar.gz` 放入 Linux 工程的 target 目录。运行 `tools/test-setup` 验证安装逻辑。测试使用临时目录和模拟服务，不会接管显示器。

维护者可在干净的 Git 工作区备齐两个程序，执行 `portable/bundle` 生成带提交号的双端包和 SHA-256 校验文件。
