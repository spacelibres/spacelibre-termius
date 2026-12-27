# spacelibre SSH

[English](README.md) · **简体中文** · [中文 Wiki](https://github.com/spacelibres/spacelibre-termius/wiki/Home-zh-CN) · [下载](https://github.com/spacelibres/spacelibre-termius/releases/latest)

支持 Windows、macOS、Linux 和浏览器 WASM 模式的 SSH 工具。Rust 负责会话、代理、SFTP、凭据与本地存储。Preact、TypeScript 和 xterm.js 界面嵌入可执行文件，使用 Wry 与系统 WebView 渲染。SSH 传输与主机密钥校验由系统 OpenSSH 执行。

[常见问题](docs/troubleshooting.zh-CN.md) · [命令与接口速查](docs/reference.zh-CN.md) · [维护与提交检查](docs/maintenance.zh-CN.md) · [正式版下载](https://github.com/spacelibres/spacelibre-termius/releases/latest)

Git 标签触发构建。已有客户端从 [GitHub 最新正式版](https://github.com/spacelibres/spacelibre-termius/releases/latest)获取经过 Ed25519 签名的更新清单。从 v0.0.36 起，发布页顶部提供 Windows x64 安装包、便携版和各自的 SHA-256。当前 Windows 版本没有 Authenticode 发布者签名。旧版启用工具仍需可信的发布者签名。

管理员可为网关手工授权的目标[绑定专用 SSH 密钥](docs/web.zh-CN.md#网关受管-ssh-密钥)，并严格核对预先验证的主机密钥。浏览器不能选择密钥路径，默认仍使用交互认证。

Linux [网站服务](docs/updates.zh-CN.md)直接运行 Rust 网关，GitHub 通知与 SSH 服务各用独立账号。生产网关无需 Python。WebView、WASM、移动端与开发工具的语言范围见[维护指南](docs/maintenance.zh-CN.md)。

## 配对桌面端

1. 在「设备同步」点「个人同步」并确认一次。桌面端生成个人账号和密码，后续同步当前和新增的 SSH 主机、请求历史、加密后的已保存密码。无需邀请码或管理员。若只想同步主机资料，可通过「快捷登录」使用独立的资料同步选项。
2. 点「复制登录信息」，将完整的 `sl1:` 串存入密码管理器。另一台电脑打开「设备同步」，粘贴到「同步账号和密码」，点「在本机恢复」。仅添加缺少的 SSH 配置，不上传新电脑上的其他主机。希望同时上传时再开启「个人同步」。
3. 要用 [Web SSH](https://termius.spacelibre.cn/quick)，在「设备同步」点一次「快捷登录」。默认浏览器自动提交一次性密码并进入工作区，剪贴板内容保持不变。个人同步的合规公网主机免管理员审批，内网和团队主机仍受权限控制。连接时核对指纹并完成主机认证。浏览器无法解密桌面备份。详见[会话、限制与旧恢复码](docs/web.zh-CN.md#设备同步)。

## 网站与操作技能

访问 [termius.spacelibre.cn](https://termius.spacelibre.cn) 办理邀请注册、SSH 登录、团队和主机授权以及 MCP 接入。管理员可通过「用户管理」添加主机、创建团队和检查成员权限，修改管理员目录后需重新登录。移动启动页预填此 HTTPS 地址，可自行更换。网关运维人员可接触终端内容，请只使用可信的网关。桌面连接仍在本机处理。详见[注册与 MCP](docs/web.zh-CN.md)。

[技能目录](https://github.com/spacelibres/spacelibre-termius/tree/main/skills)包含桌面与 SFTP、网关运维、MCP、发布部署四套中英文 Skill。将需要的技能文件夹复制到技能目录即可。技能只包含操作说明，不保存凭据。

## 本机 MCP 工具

原生网关同时提供 MCP 服务端和客户端。运行 `spacelibre-gateway --ssh-info` 可查看本机 SSH 引擎。详见 [MCP 配置](docs/web.zh-CN.md)，包括免账户的 stdio 服务端、可选主机清单和客户端命令。桌面设置提供相同的诊断报告。[文件传输](docs/features.zh-CN.md) 可选逐字节比对，远端编辑提交前也会再次检查原文。

## 自动升级

首个提供 Windows 托盘唤回的下载版本是 v0.0.59。v0.0.58 源码标签未通过依赖审计，没有发布更新包。v0.0.57 客户端可直接升级。Linux 打开保险库时需保证原有的 Secret Service 密钥集可用。

**Windows 快速唤回。** 从 v0.0.58 起，关闭空闲窗口默认保留客户端在通知区域。点击原快捷方式即可再次打开。右键托盘图标可选择“退出 spacelibre SSH”，或取消“关闭窗口后保留在系统托盘”。已登记的默认安装可勾选“登录 Windows 时在后台启动”。无需 Web 网关或管理员账户。

**Windows 首次启动。** v0.0.57 的交互式安装器在安装过程中准备 WebView2。保留“运行”勾选并点击“完成”，即可使用已准备的窗口。冷启动较慢的设备可能需要更长安装时间。静默安装和便携版在用户打开时正常启动。

**从 v0.0.56 起的 Windows 快捷方式。** 继续使用原来的客户端快捷方式即可。开启自动更新后，已通过校验的缓存新版在界面显示后，后台更新默认用户安装目录里的启动程序。首次交接可能稍慢，之后直接打开这个版本。桌面端无需启动 Web SSH 服务器。详见[适用范围与恢复](docs/updates.zh-CN.md#用户操作)。

从 v0.0.29 起，桌面发行版和运行 `serve` 的网关在后台检查并下载通过签名校验的正式版。从 v0.0.34 起，桌面端下载成功后会在空闲时自动启动新版，保留原入口。关闭所有会话标签、SFTP 和编辑窗口，清空查询和快速连接输入，等待几秒即可。更早的桌面版本首次过渡仍要退出再打开一次。从 v0.0.45 起，清单和升级包均能在网络故障时切换到网站。如果旧版已经无法访问 GitHub，需从网站手动下载一次新版。普通网关由管理员安排重启，托管 Linux 网关等待会话空闲后切换。桌面端可在 **设置 → 软件更新** 手动检查或关闭自动下载。更新附件 `.update`、`.signed` 和 `.json` 由客户端读取，无需手动解包运行。

**已在使用 v0.0.29 或更高版本的用户无需运行启用工具。** Windows v0.0.29 历史附件没有发布者签名。如果系统提示“发布者未知”，请选择“不运行”，保留 SmartScreen 防护。详见[Windows 发布者签名](https://github.com/spacelibres/spacelibre-termius/blob/main/docs/windows-signing.zh-CN.md)。旧版过渡、发布和回退见[更新指南](https://github.com/spacelibres/spacelibre-termius/blob/main/docs/updates.zh-CN.md)。

## 安装

无需登录即可从[网站下载页](https://termius.spacelibre.cn/downloads)获取安装包或便携版。Windows 安装包以 `-windows-x64-setup.exe` 结尾。如果之前下载的文件名为 `true`，请从网站重新下载。展开对应的 SHA-256 可核对完整摘要。

| 平台 | 安装与运行 |
| --- | --- |
| Android 10 及以上 | 使用 `*-android-preview.apk` 预览包，打开后输入自己信任的 HTTPS 网关地址。需要较新的系统 WebView。 |
| iPhone 和 iPad | 真机通过 Safari 打开 HTTPS 网关，可添加到主屏幕。另提供仅供 Apple Silicon 开发机使用的 iOS 模拟器包。 |
| Windows x64 | 打开[最新正式版](https://github.com/spacelibres/spacelibre-termius/releases/latest)，选择 `*-windows-x64-setup.exe` 安装到当前用户并从开始菜单启动，或完整解压 `*-windows-x64.zip` 使用便携版。下载前请阅读[签名说明](docs/windows-signing.zh-CN.md)。需要 WebView2 和 OpenSSH。自 0.0.18 起，安装版和便携版均已静态链接 Visual C++ 运行库。卸载保留用户保险库。 |
| Ubuntu 24.04 x64 | 使用 `sudo apt install ./spacelibre-ssh-*-amd64.deb`。需要图形桌面、Secret Service 与 zenity。 |
| macOS Intel 和 Apple Silicon | 双击 `*-macos-universal.pkg`，安装到「应用程序」。需要系统钥匙串。 |

移动端通过网络使用已部署的网关，安装与限制见[移动端指南](docs/web.zh-CN.md#移动客户端)。每个桌面安装包包含独立的网关程序。Windows 开始菜单打开 **spacelibre SSH Web**，按 `1` 创建账号，`2` 分配主机，`3` 启动服务，然后打开 [本机登录页](http://127.0.0.1:8787)。macOS、Linux 启动方式、多用户授权与 HTTPS 部署见[网关指南](docs/web.zh-CN.md)。浏览器使用 Rust WebAssembly 和 xterm.js，网关通过系统 OpenSSH 连接获授权的目标。网关能够接触终端输入及 SSH 口令，只在可信环境使用。

Windows 的公开签名需要已经验证的发布身份。macOS 构建尚未公证。Unix 下使用系统 Shell，凭据加密密钥保存在系统钥匙串，保险库位于 Linux 的 `$XDG_DATA_HOME/spacelibre/terminal`（默认 `~/.local/share`）或 macOS 的 `~/Library/Application Support/spacelibre/terminal`。Windows Hello 仅适用于 Windows。

功能对照基线是 Windows 商店版 Termius 10.4.1.0。当前可用于本地工作流，**未达到全功能等价**。这是独立实现，自托管的账号、同步和团队服务独立于 Termius。详见[功能对照与验证范围](https://github.com/spacelibres/spacelibre-termius/blob/main/docs/features.zh-CN.md)和 [Changelog](CHANGELOG.zh-CN.md)。

## 浏览器协作

网页端支持直接 SAML 2.0 登录、TOTP、团队读写权限、多人终端、加密文本和日志保险库、跨设备同步、集中审计及 Ansible 清单。详见[团队与网关指南](docs/web.zh-CN.md)。「快捷登录」不会自动开启上传。资料同步不含密码。「个人同步」经同意后可上传加密的已保存密码。网关还提供 Ansible 动态清单、四种云平台同步、Vanta 检查和证据提交、Ollama 和 OpenAI 终端问答、可选 Stripe 订阅和回调、自托管客服队列与逾期通知，详见[外部服务说明](docs/web.zh-CN.md#可选外部服务)。

## 直接使用

1. 在安装了 OpenSSH 客户端和 WebView2 Runtime 的 Windows 上，解压经过验证的便携包，运行 `spacelibre-termius.exe`。应用无需启动本地 Web 服务。请先核对文件的 SHA-256 和签名状态，遵守设备的发布者验证要求。
2. 在快速连接框输入 `user@host:22`、`ssh://user@[::1]:2222` 或 `sftp://user@host`。首次登录前，请通过可信渠道核对服务器指纹。也可以点击 PowerShell 或命令提示符打开本机终端。
3. 在「主机」中新建分组和主机。将端口留空，才能继承上级分组端口。手动设置的身份字段优先于分组默认值。HTTP CONNECT 或 SOCKS5 代理按最近分组继承，主机可以覆盖或选择直连。不要同时配置跳板和代理。导入 OpenSSH 配置时会先预览具体主机，跳过通配符、Match 作用域和执行指令。系统 OpenSSH 在实际连接时仍会使用适用的本机配置。
4. 在「密钥与身份」中生成密钥对或选择已有文件。生成完成后把私钥路径关联到身份或主机。使用硬件密钥、WSL、X11 或 Mosh 需相应设备、组件和服务器支持。
5. 在「端口转发」保存规则并启动。规则在独立标签中运行，关闭对应会话即可停止。客户端请求回环地址，远程转发还受服务器 GatewayPorts 策略影响，请与管理员核实实际监听范围。转发会话认证成功后可能没有额外输出。
6. 在主机或 SSH 终端打开 SFTP。单击目录进入，单击普通文件传输，远程文件悬停时出现编辑、权限、重命名和删除操作。勾选多个文件或用栏头的全选框，点击上传或下载，展开传输队列查看逐项结果。目录和链接不参与批量勾选。用单个目录行上的箭头传输整棵目录。需要关闭窗口后恢复时，开始前勾选「在保险库中保留未完成队列」，重新打开两侧原主机和目录，再确认续传。详见[限制和冲突处理](docs/features.zh-CN.md)。主机编辑窗口还可在本机检查 OpenSSH 公钥证书。
7. 在进度条旁暂停、继续或取消当前批次。阻塞读写也能接收控制指令。新传输采用 `.spacelibre-part` 暂存，核实长度并关闭后才提交，提交发出后无法撤销。本地要求支持硬链接，远端需要 SFTP v3 不覆盖重命名。某个文件失败时后续项目继续执行。普通上传下载不会覆盖同名文件。取消或断线可能留下不完整文件。
8. 重新连接后打开原来的两个目录。存在暂存文件或非空且更短的同名目标文件时，可在源文件行点击「断点续传」。确认方向、文件名和字节数后，程序先逐字节核对已有部分，匹配后才追加。核对也会产生网络流量，上传续传需要远端读写权限。请避免传输期间修改两端文件。

9. 在 SFTP 左栏选择另一台已保存的 SSH 主机，确认两栏的账号、地址和目录，再把普通文件或已勾选的多项拖到对面。也可以使用行尾箭头和队列按钮。客户端通过两条独立的 SFTP 连接分块转发文件，不在本地落地中转文件。两端都需要通过主机验证。左栏切回本地后恢复上传和下载。仅支持面板间拖放，文件管理操作在右栏。
10. 在同一标签内分屏，拖动分隔条调整相邻两栏。分隔条获得焦点后，方向键每次调整 5%，按 Home 或双击恢复均分。放大一个窗格时其他连接保持在线。**广播开启时，隐藏的窗格也会收到输入。**
11. 在终端工具栏保存工作区。再次打开时根据已保存的主机和本机 Shell 新建会话，恢复方向、比例、选中窗格和放大状态。工作区不保存屏幕内容或密码副本。请先保存快速连接的主机。缺少主机或本机 Shell 时先编辑工作区。打开工作区会应用主机的启动命令，直接复制当前会话会跳过启动命令。

| 快捷键 | 操作 |
| --- | --- |
| Ctrl + K | 选择连接 |
| Ctrl + T | Windows 新建 PowerShell，macOS 与 Linux 使用绝对路径的 `$SHELL` 或 `/bin/sh` |
| Ctrl + W | 关闭当前会话标签 |
| Ctrl + PageUp / PageDown | 上一个或下一个标签 |
| Ctrl + Alt + 方向键 | 按窗格顺序切换焦点 |
| Ctrl + Shift + Enter | 放大当前窗格或还原布局 |
| Ctrl + Shift + D / Alt + Shift + D | 分别在新标签或当前分屏中新建相同连接。串口、转发和密钥生成除外 |
| Ctrl + Shift + F | 查找终端内容，可区分大小写、全字匹配。Enter 向后查找，Shift + Enter 向前查找 |
| Ctrl + Shift + M | 在终端当前光标行插入临时标记 |
| Ctrl + Shift + ↑ / ↓ | 跳转到上一个或下一个提示符或手动标记 |
| Ctrl + Shift + P | 活动终端未广播时，从片段和手动保存的命令中补全 |
| 终端内单击右键 | 有选区时复制，成功后清除选区；没有选区时粘贴。多行仍需确认。按住 Shift 可保留原菜单。远端程序接管鼠标时优先交给远端 |
| Ctrl + Shift + C / V | 复制选区或粘贴。含换行的内容需确认后才会发往终端 |

终端可以识别 Shell 发出的 OSC 133 A 提示符标记。未启用 Shell 集成时可手动标记。每个会话最多保留 512 个标记，移出回滚区或重新连接后失效。标记功能只定位行，不记录命令。

在「已知主机」页查看当前用户默认 `known_hosts` 中的 SHA256 指纹。支持按主机、算法、标记和指纹搜索，指纹检索区分大小写。复制后可与管理员通过可信渠道提供的指纹比对。哈希主机字段按原文显示。此页面不会修改信任记录。

连接前，桌面端通过系统 OpenSSH 的 `ssh -G` 检查有效配置。高级设置中的「仅连接已验证的主机」要求预先登记。系统严格验证策略会保留，其余模式至少需要手动确认新密钥。密钥变更仍会拒绝。导入预览只读取字面字段，不执行导入文件中的命令。实际连接仍使用本机可信配置，预检与连接可能分别计算一次 Match 条件。

导入保留原 Host 别名、首个单值字段、HostKeyAlias 和按顺序排列的 IdentityFile，预览会列出跳过的指令。保存前请核对别名及文件。快速连接及导入的 SSH 配置未指定端口时使用 OpenSSH 端口。代理和保存密码需要明确端口。SSH 和 SFTP 清除继承的端口转发。代理转发和 X11 开关仅对交互 SSH 有效，SFTP 与隧道都关闭这两项。隧道遇到额外继承的转发规则时拒绝启动。

## 界面语言

在顶部语言菜单或「设置」中切换，选择「系统语言」可恢复自动识别。支持中文（简体、繁体）、英语、日语、韩语、西班牙语、葡萄牙语、法语、德语、意大利语、俄语、阿拉伯语、印地语、印度尼西亚语、越南语、泰语、土耳其语、荷兰语、波兰语、波斯语、乌克兰语、希伯来语和瑞典语，共 22 种语言、23 个选项。语言包随桌面程序与网关提供。桌面偏好保存在本地保险库中。

应用自身的菜单、对话框和常用错误使用所选语言。系统对话框、OpenSSH、远端程序的输出保持原文。部分译文由本地机器翻译起草，经重点术语校正，尚未全部经过母语校对。

## 数据与安全边界

- Windows 配置存放在 `%LOCALAPPDATA%\spacelibre\terminal\vault.bin`，通过[当前用户的 Windows DPAPI](https://learn.microsoft.com/en-us/windows/win32/api/dpapi/nf-dpapi-cryptprotectdata)加密。它不能作为跨账户迁移格式。私钥仍保存在原路径。不会自动读取 Termius 保险库。
- 可选 Windows Hello 在打开应用或手动上锁后验证身份。启用前请确保系统 PIN 或生物识别持续可用。锁定不会结束已运行的连接，也不能防御已控制本机用户账户的进程。应用没有独立的解锁后门。
- 使用保存的密码时，首次连接也会先显示 OpenSSH 的主机指纹。请通过独立可信渠道核对，一致后再确认。拒绝、取消或主机密钥变更时连接中止。密码自动登录仅限直连目标，限制为密码认证，与跳板链互斥。更改用户、地址或端口后请重新保存。代理目前支持无身份认证的 SOCKS5 或 HTTP CONNECT。
- 标签页可分屏，广播会把输入发送给同组的所有会话。输入口令前关闭广播。Telnet 明文传输。只对可信主机开启 Agent 转发，使用前检查启动命令和片段。日志默认手动保存，回滚内容可能包含敏感信息，导出文件为明文。
- SFTP 文本编辑限 1 MiB 内的 UTF-8 普通文件。保存时比较原文并要求服务器支持 POSIX 原子替换。比较和重命名之间仍可能发生并发写入。替换可能改变所有者、ACL、扩展属性或硬链接关系。

## 构建与验证

使用 Rust MSVC 稳定工具链、Visual Studio C++ Build Tools、Windows SDK 与 Node.js 24。以下命令在仓库根目录的 PowerShell 7 中运行。

```powershell
npm ci
npm run desktop
npm run release
```

先生成前端资源再编译 Rust。两个 npm 命令均已包含资源构建。Release 文件位于 `target\release\spacelibre-termius.exe`。仅运行 `npm run dev` 可预览界面，浏览器没有桌面 IPC，无法建立连接或保存配置。

完整测试还需 Chrome、Python 3.11+、Paramiko、rustfmt、Clippy、OpenSSL 和完整的 Git 标签历史。推荐在独立 Python 虚拟环境中安装测试依赖。

```powershell
python -m pip install paramiko==5.1.0
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.129 --locked
npm run gateway
npm run test:web
git fetch --tags
./scripts/verify.ps1 -Release
```

脚本检查版本、提交和标签，执行 TypeScript 构建、浏览器界面测试、Rust 测试、Clippy、WebView2 隔离启动、WASM 构建与双用户浏览器测试、Release 测试和 EXE 元数据校验。生成 `output\unsigned\spacelibre-ssh-版本-windows-x64.zip` 与第三方声明。回环测试只监听 127.0.0.1，使用临时账户数据、临时密钥与专用 known_hosts。测试覆盖 SFTP、两种代理登录，以及本地、远程和动态转发的双向数据收发。

使用 NSIS 3 编译 Windows 测试安装器，运行 `./scripts/installer.ps1 -Smoke`。公开发布和 Windows 代码签名见[发布说明](https://github.com/spacelibres/spacelibre-termius/blob/main/docs/windows-signing.zh-CN.md)。Windows x64 的 Cargo 配置对桌面程序和网关启用 `+crt-static`。打包时通过 Visual Studio Build Tools 的 `dumpbin` 检查导入表。安装测试使用独立配置目录启动已安装的程序。Linux 和 macOS 的构建步骤见 [桌面打包工作流](.github/workflows/desktop.yml)。构建产物由 GitHub Actions 保存，不会提交二进制到源码目录。获得发布授权后在持有更新密钥的 Windows 发布机上运行 `npm run publish:update`，按[更新指南](docs/updates.zh-CN.md)验收安装包和应用内更新。

## Git 版本规则

从 0.0.0 开始，每个已验证的提交只递增一次补丁版本。先同步模块说明和 `CHANGELOG.md`，再提交代码、版本文件、锁文件、文档和测试。开发、验证、打包与发布的完整操作顺序见[维护指南](docs/maintenance.zh-CN.md)及[仓库规则](AGENTS.zh-CN.md)。

执行 `npm ci` 会自动启用本仓库的 Git 钩子。运行 `npm run docs:sync` 更新命令速查，暂存后执行 `npm run docs:staged`。提交前检查读取暂存内容，未暂存的说明不会通过检查。实际行为、失败处理和未验证的限制仍需逐条审阅。

## 视觉资源

采用 [spacelibre VI](https://vi.spacelibre.cn/) 1.5.34 的[版本化源文件](https://github.com/spacelibres/vi/tree/b9d766e3eb4dd8cef87d97f5792703ecab24a2b2)。`ui/vi` 保留官方横版、图标 SVG 与六套调色板。应用在渲染时按环境映射行星、轨道和字标颜色，保留遮罩与轮廓。Windows EXE 图标固定使用默认蓝色方案。
