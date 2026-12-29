# 维护与提交检查

[English](maintenance.md) · **简体中文** · [中文 Wiki](https://github.com/spacelibres/spacelibre-termius/wiki/Home-zh-CN) · [下载](https://github.com/spacelibres/spacelibre-termius/releases/latest)

## Rust 源码规则

提交钩子用 rustc 编译暂存的 `scripts/rust-policy.rs`。CI 重复检查索引并测试规则本身。存量文件列表以 `v0.0.43` 为基线。完成替换时删除相应条目。新增源码文件必须使用 Rust，例外限于 web/ 内、web/src/ 外与 WASM 浏览器绑定相关的 TypeScript 和 TSX。网关、通知接收器与镜像各有独立服务单元。三个服务必须直接调用指定的 Rust 子命令。配置只作声明用途。暂存后可用 `rustc --edition 2024 scripts/rust-policy.rs -o output/rust-policy.exe` 编译，再运行该程序。

检查覆盖路径和 systemd 入口，文件内部仍需代码审查。已有桌面 WebView 的 TypeScript 和 Preact、xterm.js、Java 与 Swift 启动器、打包签名工具、Git 钩子和测试框架仍在使用。Python 与 Paramiko 仅为临时 SSH/SFTP 测试服务所用，应用运行时不得依赖它们。维护这些部分时将可复用逻辑移至 Rust。

## 编译空间管理

使用支持 [build.build-dir](https://doc.rust-lang.org/cargo/reference/config.html#buildbuild-dir) 的稳定版 Cargo。本工程关闭增量编译。桌面中间文件存放在 `target/objects`，网关和 WASM 中间文件存放在 `web/target/objects`。请勿在这些 Cargo 目录中手工保存资料或应用数据。

使用 `npm run desktop`、`npm run release`、`npm run gateway` 或 `npm run build:web`。Rust 工具运行对应的内部 `:stage` 子步骤，正常结束和报错返回时都回收缓存。Windows 验证无论是否传入 `-Release` 都会在最后清理。同一轮内的子步骤共享依赖，仅允许在完整流程内调用。

默认目标目录中，桌面编译成功后，按本轮选择保留调试版或发布版程序，清除另一份程序以及生成的依赖清单、符号和中间库。清理后再启动桌面。网关和 WASM 是独立交付物。子步骤失败时不选择替代程序。下次构建要重新编译依赖。

手工运行 Cargo 或强制中断后，必须执行 `npm run clean:build`。直接编译桌面成功后追加 `-- --debug` 或 `-- --verified` 选择调试版或发布版。检查结果，遇到占用时等待构建结束再执行。旧布局、链接、外部目标和自定义缓存需要另行核对。清理本轮自行生成的临时文件。

完整验证运行 Rust 测试，覆盖桌面程序选择、锁、重复清理、发行文件不全与文件选择。清理后检查桌面程序、网关、WASM 及发布包摘要。另见[本地发布包保留规则](updates.zh-CN.md)。

## 集成检查

Rust 网关测试包含离线 Webhook 验证，浏览器测试覆盖隔离注册、MCP、右键复制粘贴与公开下载目录。逐个验证实际保存的文件名，覆盖服务器未发送 Content-Disposition 的情况。检查明暗主题的门户链接。使用隔离缓存模拟 GitHub 不可达，按签名清单逐个核验镜像文件。SSH 测试使用与 CI 相同的 Python 3.13。SFTP 测试服务独立规范化虚拟 POSIX 路径，不依赖 Windows 盘符语义。按功能同步维护 `skills/` 中四套双语技能，验证 SKILL.md 元数据、指南链接和凭据处理。网站变更检查桌面和移动宽度，并单独验证真实 Webhook。

Windows 工作流在解压前验证 Windows x64 wasm-bindgen CLI 归档的 SHA-256，版本和摘要须一起更新。CI 中的 SSH 测试服务允许两次连接间隔最多 180 秒。Windows 工作流安装与锁定的 Playwright 版本匹配的 Chromium。复现时运行 `npx playwright install chromium`，设置 `CI=true` 与 `BROWSER_CHANNEL=chromium`，再跑界面与网关测试。托管环境单项界面操作限时 20 秒，网关流程总计 180 秒。本地默认桌面操作 4 秒、网页操作 8 秒、网页总计 80 秒。核对渲染后提示符跳转和取消后恢复队列。集成失败时即使已有安装包也要暂停发布。

主分支推送和拉取请求通过只读仓库权限运行[集成工作流](../.github/workflows/integration.yml)。Windows 覆盖界面、类型、桌面 Rust、回环 SSH/SFTP、WASM、网关、MCP 和浏览器流程。RustSec 与 npm 依赖检查另有每周定时任务。停止维护的包和已知漏洞应分别评估。Linux 通过 `dbus-secret-service-keyring-store` 直接选择同步的 `dbus-secret-service` 适配器。执行 `cargo tree --locked --target x86_64-unknown-linux-gnu -e features -i dbus-secret-service` 并确认启用了 `crypto-rust`。两个锁文件都要完整审计，包括未启用的可选依赖。更换适配器时，用隔离的 D-Bus 会话和临时密钥环验证旧保险库可读、保存后新旧版本均可重新打开、文件存在时不会替换缺失的密钥。

构建网关后运行 `npm run test:web`，其中 MCP 测试核对协议发现、旧版初始化、分页、环境过滤和账户停用。本机发布验证包含离线和回环用例。两个联网用例默认标为忽略，正式发布后按[升级指南](updates.zh-CN.md)单独验收。

## 文档对应关系

每次提交同时更新本表涉及的说明。跨模块改动按每一行分别核对。新增文件、删除和改名均计入变更。只修内部实现时，记录实际修复的边界、回归场景或验证方法。仅改文档时，仍要维护版本、锁文件、速查页和变更日志。

| 修改范围 | 同步文档 |
| --- | --- |
| 桌面 Rust、界面、VI、语言、桌面测试 | [功能表](features.zh-CN.md)或[使用说明](../README.zh-CN.md) |
| Web 网关、WASM、浏览器、网关测试 | [网关指南](web.zh-CN.md) |
| Android、iOS、移动入口及移动测试 | [网关指南](web.zh-CN.md)或[功能表](features.zh-CN.md) |
| 更新内核、旧版启用工具、更新界面、更新发布、构建归档提取和校验 | [更新指南](updates.zh-CN.md) |
| Windows 签名、运行库、安装器与签名测试 | [签名说明](windows-signing.zh-CN.md)或[使用说明](../README.zh-CN.md) |
| 版本、文档检查、Git 钩子、验证脚本和文档工作流 | 本指南或[工程规则](../AGENTS.zh-CN.md) |
| 构建、依赖、其他打包和新增未分类文件 | [使用说明](../README.zh-CN.md)或本指南 |

默认文件使用英文。请将英文和对应的 `.zh-CN.md` 一起维护并暂存。版本文件的纯补丁号变动不额外触发依赖文档规则。测试与说明应具体到修改的功能。说明中写清入口、默认行为、操作示例、故障处理、适用系统和验证范围。新增命令时同步 Rust 的 `USAGE`、分发逻辑、[网关指南](web.zh-CN.md)和测试。新增目录时同步 [检查脚本](../scripts/docs.mjs)的文件映射。

## 初始化

在完整 Git 克隆中运行 `npm ci`。项目的 `prepare` 只对本仓库设置 `core.hooksPath=.githooks`。已有依赖时可直接运行 `npm run prepare`。使用 `git config --local --get core.hooksPath` 核对。发现自定义钩子时初始化会停止，先将原有逻辑与本仓库检查合并，避免覆盖。禁用 npm 生命周期脚本的环境需显式运行初始化。

## 提交顺序

1. 运行 `git status -sb` 和 `node scripts/version.mjs`，确认基线。完成实现与针对性测试，按上表核对所有涉及的文档。
2. 在[英文变更日志](../CHANGELOG.md)和[中文变更日志](../CHANGELOG.zh-CN.md)第一条历史记录之前新增一个版本，标题格式为 `## [0.0.N] - YYYY-MM-DD`。使用北京时间，末位比上一版大 1。用列表说明行为变化，另加英文 `### Verification` 和中文 `### 验证` 小节和结果列表。标注失败、跳过或仍需真实环境的部分。
3. 在仓库根目录运行以下命令。第二条命令先构建桌面资源供 Rust 嵌入。生成的[速查页](reference.zh-CN.md)必须与代码一致。

```sh
node scripts/version.mjs --bump
npm run build
cargo check
cargo check --manifest-path web/Cargo.toml
npm run docs:sync
npm run docs:check
npm run test:docs
```

4. 按[完整验证步骤](../README.zh-CN.md#构建与验证)准备依赖，提交前在 Windows 执行 `./scripts/verify.ps1 -Release -Pending`。涉及打包时执行 `./scripts/installer.ps1 -Smoke`。确认测试结果后更新验证记录。普通测试输出位于 `output/unsigned`，签名验证和正式发布分开进行。
5. 用 `git add --` 指定本次文件，检查 `git diff --cached` 和 `npm run docs:staged`。提交时自动执行空白检查和暂存快照检查。漏暂存的工作区说明不能补齐暂存区的缺口。修改后重新暂存并复查。
6. 以 `v0.0.N 具体变化` 为提交信息，使用 `git tag -a v0.0.N -m "版本说明"` 创建同一提交的带注释标签。将 N 和说明替换为本次实际内容。执行 `node scripts/history.mjs` 和 `npm run docs:history`。主分支按项目流程使用 `git push --atomic origin main --follow-tags` 推送。

## 发布 Wiki

执行 `npm run docs:wiki`，检查工作区并将两种语言的页面、侧栏与页脚生成到 `output/wiki-pages`。该命令不会上传。获得发布授权后，克隆 `https://github.com/spacelibres/spacelibre-termius.wiki.git` 或快进更新已有的 Wiki 检出目录。对比生成结果和现有页面，保留独立编辑，审核后在 Wiki 仓库提交并正常推送。检查[首页](https://github.com/spacelibres/spacelibre-termius/wiki)和[中文首页](https://github.com/spacelibres/spacelibre-termius/wiki/Home-zh-CN)的链接。Wiki 独立于应用源码管理版本。

## 发布验收

推送后核对文档检查和跨平台构建。在授权发布时使用持有本地更新密钥的 Windows 账户运行 `npm run publish:update`。核对 Windows 安装包、便携版、签名状态和对应的 SHA-256。带发布者签名的安装包及启用工具另走[发布者签名流程](windows-signing.zh-CN.md)。在 Windows 使用 `node tests/update-channel.mjs` 验证发布归档、签名和附件限制。按[更新指南](updates.zh-CN.md)核对 GitHub Latest 与源码版本、事件工作流、清单签名、实际下载、试启动和重启后的版本。发布失败时记录卡住的步骤和仍可用的版本，不把成功构建当作用户已收到更新。

## 检查范围和限制

- 工作区检查验证两套 Cargo 与 npm 的版本、变更日志首条、速查页、Markdown 行内相对链接和标题、网关配置变量、更新间隔和迁移版本等。速查页从源码提取网关帮助、HTTP 路由、更新平台、语言和 npm 命令。
- 提交检查还会对照父版本，要求原有变更日志保持不变，并核对每个修改模块对应的手写文档。只改排版、注释或替换版本号不算有效说明。
- 推送前及 GitHub 的分支、标签和拉取请求检查以 v0.0.30 为历史基线，按第一父链逐次验证版本、变更记录和模块说明，防止后续补写掩盖漏项。检查脚本有变动时，旧版本保留速查页版本核对，使用当前脚本生成的版本做完整内容核对。标签打包和正式更新发布前复查版本历史。使用完整克隆和全部标签，按单线历史维护本仓库。GitHub Actions 中执行版本历史检查的任务应以事件提交 SHA 和 `fetch-depth: 0` 检出。按标签引用检出时，当前标签在运行器上可能只保留提交对象，导致 `commit` 与 `tag` 校验失败。保留注释标签检查，通过 `git ls-remote` 核对远端的标签对象和对应提交。
- 自动检查能识别结构、字段与对应文件变化。文字是否准确、命令是否可复现、权限与限制是否完整仍须人工审阅。GitHub 检查报告失败不会撤销已经到达远端的提交。
