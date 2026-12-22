---
name: spacelibre-ssh
description: 操作 spacelibre SSH 桌面终端、配置、密钥、隧道与 SFTP，排查连接问题。
---

# spacelibre-ssh

[English](SKILL.md)

先查[功能矩阵](https://github.com/spacelibres/spacelibre-termius/blob/main/docs/features.zh-CN.md)和[连接指南](https://github.com/spacelibres/spacelibre-termius/blob/main/README.zh-CN.md)，确认系统、当前版本、工作区、桌面或浏览器模式。仅操作已明确授权的账号和目标。

- 点桌面「设备同步」，仅在 https://termius.spacelibre.cn/quick 粘贴一次性密码，5 分钟内有效。无需邀请或注册。新设备使用最长 8 小时的临时只读网页会话。绑定已有账号是可选项，需先停止临时同步，再点「生成密码」，在已登录门户批准。不得在对话中索要密码。只同步获准的 SSH 主机。网关 SSH 与管理操作使用常规登录。
- 查看设置中的 SSH 引擎和导入预览。核对别名、有效端口、身份顺序、代理、跳板、主机密钥别名。检查公钥证书并独立核验签发 CA 与有效期。主机密钥异常时停止，独立确认轮换后才维护对应信任记录。
- 先测试单个会话，再分屏、复制或保存工作区。认证时关闭广播。确认粘贴、片段与历史记录的内容，保护日志、剪贴板和导出文件。本地终端、串口和转发需确认权限、监听地址和方向。关闭标签后核对监听已停止。
- 右键复制选区，成功后清除选区。无选区时右键粘贴。核对多行内容与广播状态。0.0.45 起，GitHub 故障时升级器可从网站获取更新。旧版无法联网更新时可先从 https://termius.spacelibre.cn/downloads 下载一次。
- SFTP 先核对两端和路径，试传小文件。目录使用行尾箭头，按需逐字节校验并事先启用队列保存。重连到原目录后确认续传，保留冲突和暂存文件。核对数量、大小和内容后再考虑移除来源。启动或运行库问题见[故障排查](https://github.com/spacelibres/spacelibre-termius/blob/main/docs/troubleshooting.zh-CN.md)。

分别报告已验证结果、网页限制和硬件待验项。
