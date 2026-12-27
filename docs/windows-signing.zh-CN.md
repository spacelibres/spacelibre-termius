# Windows 发布者签名与 SmartScreen

[English](windows-signing.md) · **简体中文** · [中文 Wiki](https://github.com/spacelibres/spacelibre-termius/wiki/Home-zh-CN) · [下载](https://github.com/spacelibres/spacelibre-termius/releases/latest)

## 对用户的影响

v0.0.29 的安装包、启用工具和程序没有 Windows 发布者签名。看到“发布者未知”时请选择“不运行”，不要关闭 SmartScreen。已经在使用 v0.0.29 或更高版本的用户无需运行启用工具，可直接在 **设置 → 软件更新** 查看自动更新状态。

Windows 通过 Authenticode 验证程序的发布者。应用内 Ed25519 签名用于验证更新清单，不能代替 Windows 的发布者证书。根据[微软的 SmartScreen 说明](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation)，公开受信任的有效签名可显示已验证的发布者，新文件仍可能因下载信誉不足而收到提示。自签名证书无法建立面向公众的信任。

## 托盘和登录启动

可选的登录启动使用当前用户的 Windows Run 项 `spacelibre SSH`，指向已登记的用户默认安装目录下的桌面程序并传递 `--background`。托盘不会注册缓存版本或 Web 网关。使用旧卸载程序前请先关闭此选项。v0.0.58 卸载器请求正常退出，只移除匹配的登录启动项。若拒绝退出或超过五秒未退出，先完成手头工作、退出再重试。隔离安装测试通过 `SPACELIBRE_EXIT_ON_CLOSE=1` 禁用托盘驻留。

## 交互式安装后的首次启动

只有 Windows 交互式安装器使用内部参数 `--prepare-install`、`--wait-install` 和 `--finish-install`，每个参数后跟安装窗口句柄。第一步隐藏启动已安装的桌面程序，用 WebView2 加载内置资源，可能创建本地网页配置目录。第二步通过 Windows 事件等待界面首次请求，上限为 15 秒。没有活动预加载时跳过等待。勾选运行并点击完成后，第三步通知同一进程继续，若进程已退出则正常启动。此时才允许访问保险库或检查更新。取消勾选运行后，隐藏进程在安装器关闭并经过两秒交接宽限期后退出。静默安装跳过预加载。

在有 WebView2 的 Windows 上运行 `cargo test --locked --test install_start -- --ignored` 进行回归测试。用新配置和隔离安装目录测量交互式安装，分别记录安装时间、点击完成到窗口出现和到工作区显示的耗时。核对窗口进程号保持不变，完成前没有保险库窗口锁。另测取消勾选运行和静默安装。

## Windows 首次下载

从 v0.0.36 起，在 [GitHub 最新正式版](https://github.com/spacelibres/spacelibre-termius/releases/latest) 顶部选择 Windows x64 安装包（`-setup.exe`）或便携版（`-windows-x64.zip`）。两种下载均包含桌面程序和网关。安装包还会创建开始菜单入口。发布页列出各文件的 SHA-256，下载后可在文件所在目录用 PowerShell 查看摘要，例如以下命令检查 v0.0.36 安装包。

```powershell
Get-FileHash -Algorithm SHA256 -LiteralPath .\spacelibre-ssh-0.0.36-windows-x64-setup.exe
```

摘要不一致时不要运行。即使摘要一致，当前文件仍无 Authenticode 发布者签名，SmartScreen 可能提示“发布者未知”。请保留系统防护，设备要求可信发布者时请等待签名版。已使用 v0.0.29 或以上版本的用户可直接在应用内更新。

## 维护者配置

签名环境使用 Windows x64、PowerShell 7、NSIS 3 和 [Windows SDK SignTool](https://learn.microsoft.com/en-us/windows/win32/seccrypto/signtool)。使用下面一种签名身份，避免混用。私钥保留在硬件令牌或云端，不上传到仓库、聊天或构建产物。

### 公开受信任的代码签名证书

完成证书机构的组织或个人验证，安装证书供应商的密钥提供程序。确认当前 Windows 用户能使用该证书的私钥。网站 HTTPS 证书不具备此用途。用证书指纹精确选择身份。

```powershell
Get-ChildItem Cert:\CurrentUser\My -CodeSigningCert |
    Select-Object Subject, Thumbprint, HasPrivateKey, NotAfter
$env:SPACELIBRE_SIGNING_THUMBPRINT = '<证书指纹>'
```

### Microsoft Artifact Signing

先核对[公开信任的身份与地区要求](https://learn.microsoft.com/en-us/azure/artifact-signing/quickstart)。按[官方集成文档](https://learn.microsoft.com/en-us/azure/artifact-signing/how-to-signing-integrations)配置通过验证的 Public Trust 证书配置文件、签名权限、客户端及其 JSON 元数据。使用完整的证书主体名称核对发布者，以兼容服务的短期证书轮换。

```powershell
$env:SPACELIBRE_SIGNING_DLIB = '<微软 x64 客户端 Azure.CodeSigning.Dlib.dll 的绝对路径>'
$env:SPACELIBRE_SIGNING_METADATA = '<metadata.json 的绝对路径>'
$env:SPACELIBRE_SIGNING_SUBJECT = '<预期的完整证书 Subject>'
```

## 构建带发布者签名的安装包

```powershell
$ErrorActionPreference = 'Stop'
./scripts/windows-sign.ps1 -Mode Check
./scripts/verify.ps1 -Release
./scripts/installer.ps1 -Compiler 'makensis.exe' -Sign
```

- 打包时从当前版本生成 `output/manual` 下的使用说明、功能表、网关指南和变更日志。随包文件互相使用相对链接，其他仓库文件指向对应的 Git 标签。构建时检查文档和代码是否一致。
- 普通验证和 GitHub 构建将未签名 Windows 包放在 `output/unsigned`。`npm run publish:update` 从同一标签的 GitHub 构建归档提取已通过隔离安装测试的安装包和对应便携 ZIP，标为 `windows-unsigned`。签名清单覆盖二者，发布页明确说明发布者签名状态。该模式不发布旧版启用工具。流程及验收见[更新指南](updates.zh-CN.md)。
- `-Sign` 在临时目录签署桌面、网关和卸载程序，再生成并签署安装器。采用 SHA-256 文件摘要与 RFC 3161 时间戳。签名后执行 Windows 信任验证，要求发布者匹配且有时间戳。任何失败都会终止流程。安装测试会核对三个解包程序与签名样本的摘要，再启动并卸载。
- 验证通过后，`output` 中的安装器、便携 ZIP 和旧版启用工具可用于正式发布。启用工具与压缩包内的桌面程序逐字节相同，保留签名。版本号以程序内部版本为准。
- 放入同版本的 Linux 和 macOS 包，按[更新指南](updates.zh-CN.md)继续生成更新。使用不带选项的 `node scripts/build-updates.mjs` 打包时会重新核查 Windows 发布者签名，并将三个发布附件的校验信息纳入 Ed25519 签名。GitHub 工作流仅在附件与签名清单一致时发布更新索引。
- 发布前在未导入内部根证书的干净 Windows 系统上确认文件属性中的发布者和时间戳。开发机对某个企业证书的本地信任无法保证其他系统也信任它。
