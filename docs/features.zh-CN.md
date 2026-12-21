# 功能对照与验收记录

[English](features.md) · **简体中文** · [中文 Wiki](https://github.com/spacelibres/spacelibre-termius/wiki/Home-zh-CN) · [下载](https://github.com/spacelibres/spacelibre-termius/releases/latest)

2026-12-20 检查了本机 Microsoft Store 包 `Crystalnix.Termius`，版本 `10.4.1.0`，x64。功能条目参照 [Termius Windows](https://www.termius.com/free-ssh-client-for-windows) 和 [Termius 官方功能表](https://termius.com/pricing)。公开功能表随时间和套餐变化，不能证明此安装版本或当前账户拥有每个条目。未登录原软件、读取其用户资料、复制其实现或逐屏比对。

## 2026-12-21 对照范围

连接前，桌面端通过系统 OpenSSH 的 `ssh -G` 检查有效配置。高级设置中的「仅连接已验证的主机」要求预先登记。系统严格验证策略会保留，其余模式至少需要手动确认新密钥。密钥变更仍会拒绝。导入预览只读取字面字段，不执行导入文件中的命令。实际连接仍使用本机可信配置，预检与连接可能分别计算一次 Match 条件。

导入保留原 Host 别名、首个单值字段、HostKeyAlias 和按顺序排列的 IdentityFile，预览会列出跳过的指令。保存前请核对别名及文件。快速连接及导入的 SSH 配置未指定端口时使用 OpenSSH 端口。代理和保存密码需要明确端口。SSH 和 SFTP 清除继承的端口转发。代理转发和 X11 开关仅对交互 SSH 有效，SFTP 与隧道都关闭这两项。隧道遇到额外继承的转发规则时拒绝启动。

Windows 回环用例覆盖暂存恢复和目标冲突，流测试覆盖截短、增长及阻塞读写。元数据检查无法识别所有等长并发修改，传输期间请保持源文件不变。

本轮参照 [Termius 工作区](https://termius.com/blog/workspaces-focus-without-losing-context) 检查分屏、放大、广播与模板，参照 [Termius Windows](https://www.termius.com/free-ssh-client-for-windows) 检查分组代理和文件拖放。结合 [Windows Terminal 窗格](https://learn.microsoft.com/en-us/windows/terminal/panes)、[Shell 集成](https://learn.microsoft.com/en-us/windows/terminal/tutorials/shell-integration) 与 [iTerm2 Shell 集成](https://iterm2.com/documentation-shell-integration.html) 的使用方式，增加复制会话和按提示符跳转。快捷键与实际限制见[使用说明](../README.zh-CN.md#直接使用)。下表按实际实现和测试记录范围，未验证原软件全部付费服务、各平台行为或与每个版本逐项一致性。

## 本地工作流

| 功能 | 本项目实现 | 验证与边界 |
| --- | --- | --- |
| 跨平台安装 | Windows x64 NSIS 和便携 ZIP、Ubuntu 24.04 amd64 DEB、macOS Intel / Apple Silicon 通用 PKG | Windows 验证安装、卸载和启动。Linux 和 macOS 通过 CI 构建和包内容检查，未实机逐项验收桌面交互 |
| 应用内更新 | 桌面端和网关服务定时检查正式版，支持手动检查和停用下载。校验更新清单与程序。桌面端从 v0.0.34 起空闲时自动重启，打开的标签、SFTP、编辑、应用锁和保存错误阻止切换。网关在下次启动时切换版本 | Windows 使用隔离测试程序验证线上下载和下次启动，另从 v0.0.29 网关入口验证升级到 v0.0.34。另有窗口交接、空闲判断及损坏回退测试。网关重启后网页重新加载 WASM。移动原生外壳独立分发，详见[更新指南](updates.zh-CN.md) |
| Windows 发布者签名 | 使用本机证书或 Microsoft Artifact Signing，测试包和正式包分开存放 | 已使用微软签名样本和未签名样本测试发布者校验，尚未完成本项目公开签名。应用内更新单独校验 Ed25519 签名，从 v0.0.36 起，安装包和便携包的大小、摘要列入更新清单，发布页明确标注缺少 Windows 发布者签名。启用工具仍需发布者签名。v0.0.29 历史附件仍未签名，详见[签名说明](windows-signing.zh-CN.md) |
| 浏览器与多用户 | [Rust WASM 及网关](web.zh-CN.md)、账号令牌、逐主机授权、撤权、独立已知主机文件、SSH 标签页 | Chrome 双用户回环验证。网关可接触终端内容。仅密码与键盘交互认证。浏览器无 SFTP、端口转发或本机终端 |
| SSH 交互终端 | 系统 OpenSSH、Windows ConPTY 或 Unix PTY、xterm.js、重连、查找、复制粘贴 | 真实本机 SSH 子进程通过公钥、密码、HTTP 与 SOCKS5 代理登录。WebView2 的真实终端冒烟测试使用 CMD。未逐项验证远端全屏 TUI |
| 终端阅读和输入 | 桌面与网页支持区分大小写和全字查找、上一个和下一个提示符、手动标记、多行粘贴确认 | Chrome 模拟终端验证同一行的部分匹配和全字、OSC 133 A 定位、拒绝多行粘贴。只接收 Shell 已发出的提示符标记，不注入脚本。手动标记限普通屏幕回滚区 |
| SFTP | 双栏、多选、面板间拖放、双远端普通文件复制、上传下载队列、进度、暂停、继续、取消、双向断点续传、建目录、重命名、删除、chmod、文本编辑 | 回环测试覆盖传输、续传与内容冲突、中文、原子替换、目录操作和 chmod 报文。测试服务器模拟 POSIX 权限，队列交互使用模拟 IPC，暂停取消另用 Rust 字节流验证。两条独立连接在同一回环 SSH 服务器测试双向复制、拒绝覆盖和续传前缀核对。双远端复制或续传会等待两端文件关闭后才报告成功，使用延迟关闭的源文件验证续传后立即删除。异地双机传输和原生 WebView 拖放待实测。暂不支持从系统文件管理器拖入、递归和队列持久化 |
| 本地终端、Telnet、串口、Mosh | Windows 的 PowerShell、CMD、WSL，Unix 的系统 Shell，Telnet 基础选项协商，串口 8N1，外部 mosh 或 mosh.exe | 已验证 CMD 和 Telnet 分包协商。WSL、真实串口和 Mosh 服务器未实测 |
| 端口转发 | 本地、远程、动态 SOCKS 的独立会话 | 三种模式均已通过 Windows OpenSSH 子进程的 IPv4 回环双向数据测试。IPv6 只验证参数格式，跨网络和长连接待实测 |
| 连接选项 | 跳板链、Agent 和 X11 转发、保活、SetEnv、启动命令 | 主要验证参数。环境变量依赖服务端 AcceptEnv，启动命令面向 POSIX shell |
| 代理 | HTTP CONNECT、SOCKS5，支持分组继承、主机覆盖和显式直连 | 两者均已验证实际代理子进程和回环 SSH 登录。暂不支持代理认证 |
| 主机、分组与身份 | 嵌套分组，端口、代理、跳板和身份继承，标签、收藏、搜索、复制、导入配置 | 浏览器测试使用模拟 IPC，检查保存和继承。导入仅覆盖具体 Host 的常用字段 |
| 密钥与认证 | 指定私钥路径、SSH 证书、系统 Agent、ssh-keygen、FIDO2 算法入口、绑定目标的可选密码 | 公钥与密码通过本机测试。证书、硬件密钥、交互式 Windows 凭据提示均未实测 |
| 主机指纹 | OpenSSH 主机校验、只读 known_hosts、SHA256 指纹搜索与复制、CA 和吊销标记 | 已验证保存密码时首次拒绝、确认、可信重连以及密钥变更拒绝。未知指纹的非交互连接被拒绝。临时 Ed25519 密钥的指纹与 ssh-keygen 一致。暂不编辑信任记录，也不展开自定义路径或哈希主机名 |
| 本地保险库和应用锁 | Windows 使用 DPAPI，可选 Windows Hello 启动验证和手动锁定。macOS 钥匙串与 Linux Secret Service 保存本地保险库的加密密钥 | 已验证加密替换、损坏检测、验证开关与锁定状态机。真实 PIN 和生物识别需人工验收 |
| 窗口和工作区 | 多标签、复制会话、分屏调宽调高、单窗格放大与还原、同组广播、保存当前布局 | 模拟会话测试拖动、切换焦点、放大和恢复。模板保存已存主机引用、本机 Shell 标识、方向、比例和焦点，不恢复旧进程和输出。暂不支持任意嵌套分屏 |
| 命令片段 | 文件夹、参数、多会话发送、选择是否执行 | 已验证编辑和目标选择。暂不含共享库、远程调度与复杂自动化 |
| 历史与补全 | 最近连接、显式保存的本地命令历史、Tab 补全 | 不抓取 Shell 全部历史，桌面端不提供模型补全。网页的 AI 面板仅处理用户主动发送的问题 |
| 日志 | 手动存档回滚区、全文筛选、书签、明文或 ANSI 导出 | 已验证模拟终端存档、查看和书签。无自动跨设备录制、回放和团队保留策略 |
| VI 外观 | 官方 SVG、六套预设、明暗主题、字号与光标设置 | 检查 1280×820 和 800×540，自动断言六套行星颜色、双远端地址深色前景与窄窗溢出 |
| 界面语言 | 22 种语言，含简繁中文共 23 个本地化选项。阿拉伯语、波斯语和希伯来语使用从右至左的布局 | 自动检查词条、占位符、界面切换、重载、分屏和主机名称保留。部分译文尚待母语校对。系统和服务器输出沿用原文 |

## 自托管服务与平台

| 功能 | 已验证 | 边界 |
| --- | --- | --- |
| 个人与团队保险库 | Web Crypto 加密文本、手动归档日志、跨浏览器刷新、并发版本检查、成员读写权限 | 密钥需另行备份及分发，不同步桌面本地保险库 |
| 终端协作与团队管理 | 按团队和主机双重授权、旁观与共同操作、撤权断线、管理员本机命令和菜单、JSONL 集中审计 | 仅同一网关进程，审计无远端命令全文或防篡改服务 |
| API Bridge 与 Ansible | 已授权主机只读 API、动态清单 JSON | 不兼容 Termius 私有 API，不代管远程自动化执行 |
| 账号安全 | TOTP 二次验证、直接 SAML 登录、代理身份与域名名单、禁用和令牌轮换 | 使用本机 IdP 验证签名、过期和重放，未接入真实企业租户或单点登出。Windows Hello 仅用于本机锁 |
| 移动使用 | 手机尺寸网页、触控辅助按键、Android 预览和 iOS 模拟器客户端的多语言入口 | 通过 HTTPS 网关使用 WASM，尚未做真机验收或商店分发，不提供离线 SSH |
| 云主机 | DigitalOcean、AWS、Azure、GCP 查询、计划预览、按实例授权、定时同步与撤权 | 使用样例验证，依赖受信的云账号和官方 CLI 或导出文件，无真实云账户测试 |
| Vanta 与 AI | Vanta 分页、失败实体、审计汇总、证据上传和提交、Ollama 和 OpenAI 网页问答、选区草稿、配额及本机问答 | 未实连 Vanta 或真实模型，仅显式上报证据及提问，不自动执行命令 |
| 订阅与工单 | Stripe 订阅结账、验签回调、定期核对、客户门户和到期限制、多轮工单、客服队列、分派、回复时限和超时通知 | 已验证本地签名事件和双账号工单。未做生产支付或真实外部通知验收，未提供人工坐席或企业 SLA |

详见[部署及协作说明](web.zh-CN.md)。外部集成需自行配置服务和权限。

## 代码和验证入口

| 模块 | 实现位置 | 验证入口 |
| --- | --- | --- |
| 桌面会话、认证和文件 | [Rust 核心](../src/lib.rs)、[桌面入口](../src/main.rs)、[界面](../ui/main.tsx) | `cargo test --locked -- --include-ignored`、`npm test`、Windows 的 `--smoke` |
| 多用户服务与浏览器 | [网关](../web/src/main.rs)、[WASM](../web/src/lib.rs)、[网页](../web/main.tsx) | 构建网关后执行 `npm run test:web` 和网关 Cargo 测试 |
| 移动客户端 | [入口生成](../mobile/prepare.mjs)、[Android](../mobile/android/MainActivity.java)、[iOS](../mobile/ios/Main.swift) | `node tests/mobile.mjs`、`node tests/mobile-https.mjs` 和各平台打包流程 |
| 发布与更新 | [更新程序](../updates/mod.rs)、[安装器](../scripts/installer.ps1)、[发布检查](../scripts/publish-update.mjs) | `node tests/update-channel.mjs`、Windows 的签名样本及隔离安装测试 |

## 手工验收重点

在受控测试服务器上核对指纹、口令、证书、跳板链、保活和真实端口转发。使用备用目录验证 ACL 与权限修改，检查多会话广播范围和关闭后的资源释放。测试 Windows Hello 时先确认当前账户存在可用的解锁方式。串口与 FIDO2 应使用实际硬件验收。每次验收记录环境、步骤、预期与实际结果，验证后再更新本表。
