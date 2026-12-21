# 常见问题与排错

[English](troubleshooting.md) · **简体中文** · [中文 Wiki](https://github.com/spacelibres/spacelibre-termius/wiki/Home-zh-CN) · [下载](https://github.com/spacelibres/spacelibre-termius/releases/latest)

## 应该下载哪个文件？

在[正式版页面](https://github.com/spacelibres/spacelibre-termius/releases/latest)选择对应平台。Windows x64 需要开始菜单入口时选安装版 EXE，免安装使用请完整解压便携 ZIP。Ubuntu 使用 amd64 DEB，macOS 使用通用 PKG。Android 提供预览 APK，iOS ZIP 仅限 Apple Silicon 模拟器。`.update`、`.signed` 和 `.json` 由程序自动使用。

## Windows 提示发布者未知

当前 Windows 文件没有 Authenticode 签名。遇到提示请选择“不运行”，保持 SmartScreen 开启。对照发布页的 SHA-256 可发现下载不完整或文件内容改变。摘要一致无法验证发布者身份。详见 [Windows 下载说明](windows-signing.zh-CN.md)。

## 缺少运行库 DLL

请记录准确文件名、软件版本和报错的程序。自 v0.0.18 起 Windows x64 已静态链接 Visual C++ 运行库。确认下载了完整的新版本，避免从第三方网站单独下载 DLL。检查 WebView2 Runtime 和 Windows OpenSSH 客户端是否已安装。若问题持续，请反馈缺失组件、操作系统和架构。

## 主机密钥验证失败

暂停连接。通过独立渠道向主机管理员索取正确的 SHA256 指纹，核对地址和端口，对照只读的「已知主机」页面和交互式 SSH 提示。首次连接要先在交互终端确认匹配的指纹，再重试非交互传输。已有密钥变化时请管理员调查，确认后再维护对应的信任记录。网关各账号有独立的已知主机文件。保留严格校验。

## 为什么更新在等待？

提交或推送标签后可能还未正式发布。请对比「设置 → 软件更新」和[最新正式版](https://github.com/spacelibres/spacelibre-termius/releases/latest)，等约 15 分钟或手动检查。保存编辑，关闭全部会话标签与 SFTP，清空搜索和快速连接，解除应用锁。v0.0.34 起空闲后自动重启。v0.0.29 至 v0.0.33 首次过渡需退出再启动一次。网关由管理员重启。详见[恢复指南](updates.zh-CN.md#网关和恢复)。

## 无法断点续传

如果有 `.spacelibre-part` 暂存文件，请保留空闲的最终文件名，从源文件行选择断点续传。检查本地硬链接和远程 SFTP v3 不覆盖重命名能力。源文件大小变化后先刷新两栏。

重新打开两个目录。目标必须是较短的非空普通文件，已有部分须与源文件前缀一致。核对方向和文件权限。遇到冲突时先将不同的文件另存，再开始新传输。编辑文本失败时确认服务器支持 POSIX 原子替换。

## 浏览器无法登录或加入共享终端

检查 HTTPS 来源是否完全匹配，反向代理能否为 `/session` 升级 WebSocket。检查账号、令牌、TOTP 时钟和主机授权。加入共享终端同时需要团队权限和相同远程地址、端口、用户名的授权。详见[网关指南](web.zh-CN.md)。

## 如何反馈问题？

通过 [Issues](https://github.com/spacelibres/spacelibre-termius/issues) 反馈不含敏感信息的故障或建议。请注明版本、系统、安装方式、复现步骤、预期结果和脱敏错误。不要公开令牌、密钥、密码、私有主机地址或原始日志。涉及潜在漏洞时请先使用可用的私密报告渠道。
