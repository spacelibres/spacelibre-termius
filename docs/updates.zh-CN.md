# 应用内更新

[English](updates.md) · **简体中文** · [中文 Wiki](https://github.com/spacelibres/spacelibre-termius/wiki/Home-zh-CN) · [下载](https://github.com/spacelibres/spacelibre-termius/releases/latest)

## 本地发布包保留规则

在签名主机上执行 `npm run publish:update`。发布程序确认 GitHub Latest 后，成功钩子以 `--published` 运行 Rust 清理工具。工具检查十个带版本号的非空文件与内容一致的签名索引，在 `output/channel-0.0.N` 保留这套发行文件，清除冗余的 CI 压缩包、截至本版本的本地未签名副本和以前版本的已知发行文件。保留本地说明和较新版本。钩子不删除远端发行版和已安装程序的回滚文件。直接运行脚本会跳过 npm 钩子。若发布后清理失败，先核对 Latest 再重试清理。

## 网站独立下载

[无需登录即可下载](https://termius.spacelibre.cn/downloads)。文件存放在网站服务器上。从 0.0.45 起，桌面和网关更新器先访问 GitHub 正式版，网络故障时尝试[网站清单](https://termius.spacelibre.cn/releases/spacelibre-update-v1.json)，最后再试 GitHub API。如果清单来自网站，更新包也优先从网站获取。遇到连接重置或超时会换源从头下载。所有来源共用原公钥、版本检查、大小限制、摘要和试启动机制。验签或完整性检查失败即停止。旧版若已无法访问 GitHub，先从网站手动下载一次新版安装包或便携包。

为 slssh-mirror.service 创建独立的低权限 slssh-mirror 用户及同名组。Rust 的 `mirror-watch` 在启动时、Webhook 发布标记增加后及每小时直接检查 GitHub。清单未到或同步失败时两分钟后再试。按签名清单逐一校验六个安装包或预览包和三个更新包。文件不全时不切换公开索引。Caddy 将 `/releases/` 映射到 `/var/lib/slssh-mirror/public`。Caddy 为 EXE、ZIP、PKG、DEB 和 APK 设置 Content-Disposition 下载文件名。部署后需核对实际保存的文件名及签名清单中的摘要。版本目录包含九个文件和版本签名，验证完成后原子替换公共清单。应监测剩余空间并保留旧版以便在途下载完成。上游中断时继续提供最近一次完整版本。镜像和通知接收器使用管理员安装的程序，与托管网关分开维护。

## 网站发布 Webhook

网页界面和 WASM 内嵌于签名更新渠道中的 Linux 网关。GitHub 仓库 Webhook 启用 TLS 验证，通过 `https://termius.spacelibre.cn/hooks/github` 发送 Release JSON。此通知与校验发布渠道的 Actions 任务相互独立。解析前先验证 GitHub 的 [HMAC 签名](https://docs.github.com/en/webhooks/using-webhooks/validating-webhook-deliveries)，只接受指定仓库公开发布的正式标签。仅记录递增的补丁号，不接收下载地址或命令。

Linux 需安装 systemd、Caddy 与 OpenSSH，使用版本化[部署文件](https://github.com/spacelibres/spacelibre-termius/tree/main/deploy)。将已验证的 0.0.45 或更新版本网关安装到 `/opt/slssh/spacelibre-gateway`，属主为 root。单独创建低权限用户 slssh、slssh-hook 和 slssh-mirror。由 slssh 持有私有目录 `/var/lib/slssh/accounts`。共享密钥仅保存在 GitHub 和 root 专属的 `/etc/slssh/github.secret`。启用三个服务，只导入新增的 Caddy 站点，验证配置后再重载，并检查 HTTPS 与签名 ping。两个回环端口均不可直接对外开放。

Rust 的 `release-hook` 在回环端口 18788 接收事件，服务管理器通过 `CREDENTIALS_DIRECTORY` 提供密钥。接收器不使用网关升级缓存，只向 `/var/lib/slssh-release/published` 原子写入补丁号。运维时通过已验证的安装包更新 root 持有的程序。

Rust 的 `serve-managed` 正式构建启动时检查签名渠道，每六秒查看是否有新的发布通知，每小时另做兜底检查。清单未到或检查失败时两分钟后重试。禁用自动更新会阻止自动切换。网关空闲等待四秒后复核签名候选版本，一次性获取全部 64 个会话名额，拒绝新会话并等待 HTTP 请求结束。systemd 两秒后重启。单机切换会短暂影响新连接。分别核对投递、服务日志和 `GET /api/v1/version`。HTTP 202 仅代表接收成功。

迁移时先完成现有会话，保留旧版程序，替换三个服务单元和已验证的引导程序，重载 systemd 并重启三个服务。从 0.0.42 升级后移除临时图形库配置。恢复时先停止网关，保留账号目录，隔离异常更新缓存，恢复已验证的上个版本与配套服务单元。

Windows 试启动结束后可能短暂占用可执行文件。仅最终目录改名遇到错误码 5、32 或 33 时，在 2.75 秒内最多重试六次。签名或完整性校验失败会直接停止切换。

## 排查更新失败

查看设置或运行 `spacelibre-gateway --update-status`。更新检查失败时保留已知候选版本。可选的 `failure` 对象记录阶段、类别、可取得的系统错误码、Unix 时间，以及备用 API 也失败时的直连错误类别。不会写入原始路径、网址、凭据和原始错误文本。缓存锁冲突直接返回调用方，不覆盖正在写入的状态。中止的下载标为中断。备用 API 遇到暂时连接故障、DNS、超时或服务器错误时只重试一次。Windows 更新器优先使用显式代理环境变量，否则读取当前用户已启用的手动 HTTP 代理中适用于 HTTPS 目标的设置，并应用简单主机和域名排除项。不执行 PAC 脚本，不从 Windows 导入代理凭据。此项与主机 SSH 代理设置独立。每次请求升级包最多 30 分钟，单次网络读取最多 60 秒。数据流超时或连接被重置时，可在全新暂存目录通过下一个来源从头重试。此设置在升级到 0.0.39 之后生效，旧程序首次升级前仍有原超时限制。签名、摘要或试启动异常不会触发网络重试。

发布后使用匹配的标签，显式运行两个默认忽略的联网用例，测试使用临时存储。

```sh
cargo test --release --locked --bin spacelibre-termius published_channel -- --ignored
cargo test --release --locked --bin spacelibre-termius release_asset_api_fallback -- --ignored
```

## 用户操作

从 v0.0.55 起，Windows 桌面端在验证缓存文件和等待旧进程退出前先显示原生启动指示。签名、校验值和单窗口检查仍在读取保险库之前完成。版本探测不显示窗口。首次交接可能仍受旧启动程序耗时影响。桌面端在界面渲染后开始联网检查更新。网关检查时机保持不变。

Windows 桌面端在托盘中满足自动重启条件时，更新后仍保持隐藏。只向已校验并通过启动探测的新版传递 `--after-update --background`，启动后仍会更新原快捷方式目标。应用锁、保存和会话检查继续生效。手动安装或替换程序前请从托盘退出。升级后通过原快捷方式检查是否只恢复一个窗口。

从 v0.0.57 起，桌面端在界面就绪两秒后才首次自动联网检查更新，手动检查仍立即执行。Windows 交互式安装可提前加载内置界面资源，但要等用户选择运行才会检查缓存版本、访问保险库和安排更新。交接给已验证的缓存新版时不传递安装参数，用户只需确认一次。普通快捷方式和应用内升级不执行安装预加载。

自 v0.0.29 起，桌面端和网关服务默认在启动时检查 GitHub 正式版，并在运行期间每隔约 15 分钟检查一次。同一系统账户共用检查记录、下载目录和开关。刚完成过检查时会复用结果。桌面端打开 **设置 → 软件更新** 可以立即检查或停止自动下载。关闭开关后仍能手动检查，手动检查成功也会触发本次空闲重启。已经准备好的版本始终可在下次启动时生效。

**运行 v0.0.34 或更高版本的桌面端** 在更新就绪后自动启动新版，无需运行安装器。程序每两秒检查一次，连续至少三秒没有输入、点击或滚动，且所有标签（含已经断开的标签）、SFTP 窗口和编辑对话框都已关闭时才切换。请先完成保存、清空搜索和快速连接输入并解除应用锁。保存错误、待处理请求、Windows Hello 验证或仍在运行的连接会推迟重启。关闭自动下载后，在其他进程准备的更新不会触发当前窗口自动重启。

切换前重新校验签名、版本及全部文件，试启动桌面程序。启动请求只携带版本号。新版等待原窗口释放锁，最长 15 秒。若复验、试启动或创建新进程失败，原窗口继续运行。可在设置里重新检查，或手动退出后使用原入口打开。v0.0.29 至 v0.0.33 的桌面程序过渡时仍需退出再打开一次。

**多用户网关** 不自动重启。管理员可在维护窗口重启服务，新打开的网页和移动客户端会使用更新后的 WASM。浏览器没有权限控制服务器更新。Android 和 iOS 原生外壳仍使用原平台的分发方式。

### 自动升级后的 Windows 快捷方式

从 v0.0.56 起，启用自动更新的 Windows x64 桌面端以普通用户身份从本版本的签名缓存启动并显示界面后，启动一次后台任务。旧版自动更新程序交接到新版同样适用。程序核对当前用户的 NSIS 安装登记、默认目录 `%LOCALAPPDATA%\Programs\spacelibre SSH`、桌面程序的实际产品和版本，不依赖卸载面板的版本。用内置公钥复核发布签名和全部文件，再按清单校验待替换副本。旧程序保存到平台缓存中的 `previous-launcher.exe.bak`，只原子替换 `spacelibre-termius.exe`。快捷方式、网关、卸载程序、保险库和卸载登记保持原样。

下次通过原快捷方式直接启动这个版本。只有发现更高版本时才校验候选包，联网检查在界面显示后进行。后台任务和桌面端正常启动都不会启动 Web 服务器。准备下载好的更新包时可能短暂运行网关版本探测，探测完成即退出，不监听端口。独立的 Web 快捷方式仍可启动网关。

同版或更高版本、未知产品、已有 Windows 发布者签名的程序、链接目录、仅便携版及非默认安装均不覆盖。关闭自动下载或设置下文的管理员停用变量也不会替换。文件占用时有限次重试，失败后保留原入口，下一次满足条件的缓存启动可重试。其他平台仍使用缓存切换。在 Windows 运行 `cargo test --locked --bin spacelibre-termius launcher`，再通过真实签名更新检查快捷方式目标、文件摘要、备份及两次直接启动。

### 首次安装和旧版过渡

- **Windows x64** 已运行 v0.0.29 或以上版本时，请直接进入 **设置 → 软件更新**，无需下载启用工具。v0.0.29 的历史附件缺少 Windows 发布者签名。看到“发布者未知”时请选择“不运行”。应用内更新另用内置公钥验证 Ed25519 签名。早期 `in-app-only` 版本与当前 `windows-unsigned` 版本的 Windows 程序没有 Authenticode 发布者签名。若设备要求已验证的发布者，请等待完整签名版本。旧版用户请等待带有可信发布者签名的启用工具。工具可识别官方 v0.0.17、v0.0.18、v0.0.19、v0.0.23 和 v0.0.28 的安装版与便携版。
- **macOS、Linux** 旧程序没有自动更新入口。先使用一次带更新功能的正式版，然后继续从原应用或命令启动。系统包管理器和 Windows 卸载面板可能显示最初安装的版本，以运行时版本为准。
- **Windows 新用户** 从 v0.0.36 起，可在[最新正式版](https://github.com/spacelibres/spacelibre-termius/releases/latest)选择 `*-windows-x64-setup.exe` 或 `*-windows-x64.zip`。请先阅读[发布者签名和摘要说明](windows-signing.zh-CN.md#windows-首次下载)。文件名以 `.update`、`.signed`、`.json` 结尾的附件供更新程序使用。

## 网关和恢复

在运行网关的系统账户下执行命令。自动检查在启动桌面应用、`serve` 或 `serve-managed` 服务时运行，普通账户管理命令不会发起更新请求。

| 命令 | 操作 |
| --- | --- |
| `spacelibre-gateway --version` | 查看生效版本 |
| `spacelibre-gateway --update-status` | 查询上次检查状态 |
| `spacelibre-gateway --check-update` | 立即检查和准备更新 |
| `spacelibre-gateway --auto-update-off` | 禁止后台下载 |
| `spacelibre-gateway --auto-update-on` | 恢复后台下载 |

临时设置进程环境变量 `SPACELIBRE_DISABLE_UPDATES=1` 再从原安装目录启动，可以跳过缓存版本和联网检查。Unix 的 root 和有效用户与实际用户不同的进程不会执行用户目录中的更新。运行路径需允许执行程序。需要移除某个缓存版本时，先退出所有客户端、停止网关，再将对应的 `v版本号` 目录移出缓存。若需要长期停留在旧版，请先关闭后台下载。此操作不回退数据格式。

| 系统 | 更新缓存 |
| --- | --- |
| Windows | `%LOCALAPPDATA%\spacelibre\updates-v1\windows-x64` |
| Linux | `$XDG_DATA_HOME/spacelibre/updates-v1/linux-amd64`，默认位于 `~/.local/share` |
| macOS | `~/Library/Application Support/spacelibre/updates-v1/macos-universal` |

原始安装目录和用户保险库独立于缓存。常规升级保留最近两个通过校验的缓存版本。删除缓存不会撤销 Windows 启动程序替换。需要回退时，退出应用、移出更高版本的缓存并在停用自动下载的情况下重装经过验证的旧安装包。用于恢复的单份备份将在下次替换时更新。卸载后如需清理缓存，确认其他同账户程序不再使用它。更新失败时检查网络是否允许 GitHub 及其发布附件的 HTTPS 下载、用户目录权限和磁盘空间，然后重试。无需关闭证书验证。

## GitHub 事件和签名

[更新工作流](../.github/workflows/update.yml) 使用 GitHub Actions 原生的 [release.published Webhook 事件](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows#release)。只有公开发布的正式版可进入更新通道。事件接收端在 GitHub 内，无需额外部署 HTTP 服务或公开客户端端口。客户端定期获取[最新正式版的签名清单](https://github.com/spacelibres/spacelibre-termius/releases/latest/download/spacelibre-update-v1.json)。直接下载和网站均不可用时，使用 GitHub Releases API 按附件名称查找数字 ID 并重试，仍然验证同一签名和摘要。客户端发现新版本会有检查间隔。

### 同时发布安装包和应用内更新

发布页提供每个平台的直接下载链接、两份 Windows 文件各自的 SHA-256 和中英文升级说明。中英文发布说明分别从两份变更日志的最新记录提取，两个语言版本的更新指南均链接到对应标签。

推送提交和注释标签后，GitHub 会构建各平台产物。客户端只读取 Latest 中的签名清单。维护者在获得发布授权后，使用持有原更新密钥的 Windows 账户，在干净的完整克隆中运行下列命令。需要 Node.js 24、PowerShell 7、系统 tar 和已登录且能发布版本的 GitHub CLI。

```powershell
npm run publish:update
```

1. [发布脚本](../scripts/release-update.mjs)核对本地 HEAD、远端 main、注释标签、版本历史和文档，要求目标版本高于 Latest。构建和发布检查按事件中的提交 SHA 检出完整历史，验证注释标签仍指向同一提交。脚本最多等待对应标签的构建约 60 分钟，并行下载五份构建产物，逐个核对 GitHub Actions 构建来源和 SHA-256。ZIP 经校验后保存在 `output/channel-版本号`，使用 Windows 系统 tar 从磁盘按文件名读取，拒绝缺失或重复的目标。单份下载超时为 15 分钟。网络中断且还未创建草稿时，可重试同一命令。重试只复用摘要与本次构建一致的完整归档。仅需本地准备时使用 `node scripts/release-update.mjs`，不会上传或发布。
2. 发布脚本从同一个 Windows 构建归档提取 NSIS 安装包和便携 ZIP，执行 `node scripts/build-updates.mjs --windows-unsigned`。检查安装包版本、文件描述及未签名状态，使用便携包和其他平台归档按[固定文件列表](../updates/files.json)生成三个桌面更新。Ed25519 签名清单内的 `windows-unsigned` 标记对应六个直接下载文件（Windows 安装包和便携版、DEB、PKG、Android 预览包与 iOS 模拟器包）和三个更新包。发布说明列出 Windows 下载链接、发布者签名状态和 SHA-256。旧版 `in-app-only` 仍只允许其中四个非 Windows 下载，不向历史版本追加附件。
3. 在草稿中一起上传上述九个附件、`.signed` 和内容相同的 `spacelibre-update-v1.json`，共 11 个。切换 Latest 前核对签名、版本、附件名单、字节数和 [GitHub 提供的 SHA-256](https://docs.github.com/en/rest/releases/assets)。失败时检查草稿和构建来源，不手工发布不完整的草稿。脚本不会覆盖同名 Release。
4. 发布后由 GitHub 的发布事件再次验证历史、签名、所有附件及线上清单。核对 [Latest](https://github.com/spacelibres/spacelibre-termius/releases/latest) 版本和 [Actions 结果](https://github.com/spacelibres/spacelibre-termius/actions/workflows/update.yml)。在目标平台执行 `cargo test --release --locked --bin spacelibre-termius published_channel -- --ignored`，在临时缓存验证真实下载和试启动。用旧版网关执行 `spacelibre-gateway --check-update`，再从相同入口运行 `spacelibre-gateway --version` 确认升级生效。

### 使用 Windows 发布者签名和旧版启用工具的发布

按[签名说明](windows-signing.zh-CN.md)生成正式 Windows 附件，将同一标签且核对过来源和摘要的 DEB、PKG 放入 `output`。执行不带参数的 `node scripts/build-updates.mjs`，核验 Windows 发布者身份和时间戳，将独立安装包、便携包及启用工具纳入发布检查。使用维护者身份将这些文件、三个更新包和签名文件上传至草稿，核对后发布为 Latest。发布工作流验证通过后补齐缺少的清单，已有清单必须与签名文件逐字节一致。按上一节相同步骤验收。

客户端始终使用内置公钥验签，限定仓库、平台、规范版本号、下载和解压大小，逐项核对 SHA-256。默认两个程序试启动通过后才将临时目录改名。自 0.0.43 起，专用 Linux 网关可在服务环境设置 `SPACELIBRE_HEADLESS_GATEWAY=1`，使用单独的私有 XDG_DATA_HOME。仍须验证签名、归档和包括桌面程序在内的所有文件，只试启动网关。不要和桌面端共享服务缓存。桌面程序忽略该设置。随附 slssh.service 已启用此模式。旧 Linux 更新器首次升级仍需 GTK 和 WebKit 完成探测。新服务器可从已验签的当前包中单独提取网关。下次启动复验缓存，遇到损坏的文件则跳过该版本。检查和安装不会读取或提交保险库内容。

签名公钥保存在 `updates/public-key.txt`。发布私钥由 Windows [DPAPI CurrentUser](https://learn.microsoft.com/en-us/dotnet/api/system.security.cryptography.dataprotectionscope) 保护，文件位于发布账户的 `%LOCALAPPDATA%\spacelibre\release-keys\spacelibre-ssh-v1.dpapi`。需要妥善备份发布账户及其恢复材料，单独复制密钥文件不能保证在另一台机器上解密。不要在已有通道重新初始化密钥。轮换公钥前须用旧密钥签署过渡版本，并确保旧客户端仍有可信的升级路径。
