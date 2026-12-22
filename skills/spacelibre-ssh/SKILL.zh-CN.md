---
name: spacelibre-ssh
description: 操作 spacelibre SSH 桌面终端、配置、密钥、隧道与 SFTP，排查连接问题。
---

# spacelibre-ssh

[English](SKILL.md)

先查[功能矩阵](https://github.com/spacelibres/spacelibre-termius/blob/main/docs/features.zh-CN.md)和[连接指南](https://github.com/spacelibres/spacelibre-termius/blob/main/README.zh-CN.md)，确认系统、当前版本、工作区、桌面或浏览器模式。仅操作已明确授权的账号和目标。

- 打开「设备同步」，首次在 https://termius.spacelibre.cn/quick 粘贴一次性密码，5 分钟内有效。网站最长保持登录 30 天。仅在用户同意共享未来新增主机时启用「自动同步全部 SSH 主机」，否则「同步所选主机」。换机或停止同步前私下保存 PC 个人空间的「换机恢复码」，可在快捷登录页或新桌面端粘贴，核对后「添加主机」。不得在对话中索要恢复码。点击「Web SSH」复用当前快捷登录。在同步主机行或 Web SSH 侧栏点「申请授权」，核对 SSH 用户、地址和端口。保留运行中的终端，网关每 3 秒检查一次，批准后原地选择主机连接。撤销授权只会结束受影响的终端。管理员可在 https://termius.spacelibre.cn/?account 的「主机授权」核实申请者、空间编号和目标后批准、拒绝或撤销。同一个浏览器已有管理员会话时，可直接点「授权并连接」。不要把普通用户提升为管理员。仍需核对 SSH 主机指纹。区分退出登录、停止同步和删除空间，在共享设备上分别退出两种网页登录。
- 查看设置中的 SSH 引擎和导入预览。核对别名、有效端口、身份顺序、代理、跳板、主机密钥别名。检查公钥证书并独立核验签发 CA 与有效期。主机密钥异常时停止，独立确认轮换后才维护对应信任记录。
- 先测试单个会话，再分屏、复制或保存工作区。认证时关闭广播。确认粘贴、片段与历史记录的内容，保护日志、剪贴板和导出文件。本地终端、串口和转发需确认权限、监听地址和方向。关闭标签后核对监听已停止。
- 右键复制选区，成功后清除选区。无选区时右键粘贴。核对多行内容与广播状态。0.0.45 起，GitHub 故障时升级器可从网站获取更新。旧版无法联网更新时可先从 https://termius.spacelibre.cn/downloads 下载一次。
- SFTP 先核对两端和路径，试传小文件。目录使用行尾箭头，按需逐字节校验并事先启用队列保存。重连到原目录后确认续传，保留冲突和暂存文件。核对数量、大小和内容后再考虑移除来源。启动或运行库问题见[故障排查](https://github.com/spacelibres/spacelibre-termius/blob/main/docs/troubleshooting.zh-CN.md)。

分别报告已验证结果、网页限制和硬件待验项。
