# kvmless 1.0.0

[English](README.md) · 简体中文

两台电脑共用一台显示器，键鼠接在 Linux 上。用显示器摇杆切到 Mac，kvmless 通过 DDC/CI 读取当前输入源，并通过局域网转发键鼠。切回 Linux，键鼠也跟着回来。

1. 从同一版本的源码[构建 Linux 和 Mac 客户端](FOLLOWKVM.md#build-from-source)，分别解压[本地生成的文件](PACKAGES.zh-CN.md)。
2. 在 Mac 打开 kvmless 并允许发现。在 Linux 运行 `./linux/kvmless`，核对设备 ID 和完整指纹，再批准配对。
3. 切到 Mac 约 12 秒后切回，检查两端键鼠。按 **左 Meta + 左 Alt + S** 可释放键鼠。首次配对请保留备用输入设备。

可选用 Mac 扬声器、切换时暂停媒体、双向文本剪贴板。只连接可信设备，剪贴板可能包含密码。视频仍走显示器线缆。Windows 组合均未验证。

查看[图形配对](FOLLOWKVM.zh-CN.md)、[显示器兼容性](MONITORS.zh-CN.md)和 [SSH 安装](QUICKSTART.zh-CN.md)。
