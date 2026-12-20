# kvmless 本地构建产物

1.0.0 只发布源码。下表列出自行构建后生成的文件。每次选一组安装方式。不要在同一台电脑上同时运行多个 LAN Mouse 或 kvmless 实例。

| 连接方式 | 需要的文件 | 功能 |
|---|---|---|
| Omarchy → Mac，SSH 安装 | `kvmless-提交号.tar.gz` | 解压到 Linux，按 QUICKSTART.md 安装。包含 Mac 接收端、键鼠共享、扬声器、媒体暂停及登录自启动 |
| Omarchy ↔ macOS，图形配对 | `kvmless-Linux-x86_64.tar.gz` 和 `kvmless-macOS-arm64.zip` | Mac 点「Allow discovery」，Linux 运行 `./linux/kvmless`。向导启用 Linux → Mac 键鼠，配对后加密直连，无需 SSH，可选配 Mac 扬声器、切换暂停和双向文本剪贴板 |
| Windows → Mac（**未验证**） | `kvmless-Windows-x64.zip` 和 `kvmless-macOS-arm64.zip` | 按 Windows 包的 README.md 配对，键鼠共享，可选 Mac 扬声器、切换暂停与双向文本剪贴板。 |
| Windows → Linux（**未验证**） | `kvmless-Windows-x64.zip` 和 `kvmless-Linux-x86_64.tar.gz` | Windows 发送键鼠，Linux 使用 `./linux/kvmless receive` 临时接收。仅用模拟发送端测试过 Linux 接收端。 |

**Windows 整体状态为未验证。** 尚未使用 Windows 实机进行端到端测试。Windows 安装包保留供后续测试使用。

Mac 图形版和 SSH 安装版的应用都叫 kvmless.app，功能与所在目录不同。这两种方式只选一种。旧版 FollowKVM、Omarchy KVM 用户可继续使用现有配置，工作正常时无需为改名重装。原服务名、程序内部标识和配置路径保持兼容。

Mac 安装包使用本地临时签名，未经过 Apple 公证。Windows 安装包没有发行签名。请核对来源与校验和。
