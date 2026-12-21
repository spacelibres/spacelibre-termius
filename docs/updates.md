# 应用内更新

## 用户操作

自 v0.0.29 起，桌面端和网关服务默认在启动时检查 GitHub 正式版，并在运行期间每隔约 15 分钟检查一次。同一系统账户共用检查记录、下载目录和开关。刚完成过检查时会复用结果。桌面端打开 **设置 → 软件更新** 可以立即检查或停止自动下载。关闭开关后仍能手动检查，已经准备好的版本会在下次启动时生效。

更新就绪后正常退出并从原来的入口打开。不会调用系统安装器、自动关闭窗口、重启网关或中断 SSH、SFTP、隧道。网关管理员可在维护窗口重启服务，新打开的网页和移动客户端会使用更新后的 WASM。浏览器没有权限控制服务器更新。Android 和 iOS 原生外壳仍使用原平台的分发方式。

### 只需过渡一次的旧版用户

- **Windows x64** 支持官方 v0.0.17、v0.0.18、v0.0.19、v0.0.23、v0.0.28 的安装版及便携版。关闭桌面端和网关，保留原文件名运行[启用工具](https://github.com/spacelibres/spacelibre-termius/releases/download/v0.0.29/spacelibre-ssh-0.0.29-windows-x64-enable-updates.exe)。默认定位当前用户的安装目录，找不到时选择原便携版目录。确认旧版文件的指纹与路径后，工具从正式通道下载并替换两个可执行文件。无需再次安装。工具没有发布者证书签名，请从本项目的 Release 获取并核对 SHA256SUMS。
- **macOS、Linux** 旧程序没有自动更新入口。先使用一次带更新功能的正式版，然后继续从原应用或命令启动。系统包管理器和 Windows 卸载面板可能显示最初安装的版本，以运行时版本为准。
- **Windows 新用户** 直接使用安装包或便携版。文件名以 `.update`、`.signed`、`.json` 结尾的附件供更新程序使用。

## 网关和恢复

在运行网关的系统账户下执行命令。自动检查只在启动桌面应用和 `serve` 服务时运行，普通账户管理命令不会发起更新请求。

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

原始安装目录和用户保险库独立于缓存。常规升级保留最近两个通过校验的缓存版本和原程序。卸载后如需清理缓存，确认其他同账户程序不再使用它。更新失败时检查网络是否允许 GitHub 及其发布附件的 HTTPS 下载、用户目录权限和磁盘空间，然后重试。无需关闭证书验证。

## GitHub 事件和签名

[更新工作流](../.github/workflows/update.yml) 使用 GitHub Actions 原生的 [release.published Webhook 事件](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows#release)。只有公开发布的正式版可进入更新通道。事件接收端在 GitHub 内，无需额外部署 HTTP 服务或公开客户端端口。客户端定期获取[最新正式版的签名清单](https://github.com/spacelibres/spacelibre-termius/releases/latest/download/spacelibre-update-v1.json)。直接下载请求失败时，使用 GitHub Releases API 按附件名称查找数字 ID 并重试，仍然验证同一签名和摘要。客户端发现新版本会有检查间隔。

1. 维护者按 [Git 版本规则](../README.md#git-版本规则) 推送版本与注释标签。核对构建来源和摘要，将该标签的 Windows 便携 ZIP、Linux DEB 和 macOS PKG 放入 `output`。
2. 在持有发布密钥的 Windows 账户运行 `node scripts/build-updates.mjs`。脚本使用系统 tar 提取[固定文件列表](../updates/files.json)，保留完整 macOS 应用包，生成三个压缩更新包、Windows 旧版启用工具和一个签名文件。
3. 将这些带版本号的文件与常规安装包一起上传至草稿，核对摘要后发布正式版并指定为 Latest。使用维护者身份发布，以触发 GitHub Actions。无需把签名私钥上传到 GitHub。
4. 工作流用仓库公钥验证签名，再比对事件版本、三个附件的长度和 [GitHub 提供的 SHA-256](https://docs.github.com/en/rest/releases/assets)。通过后才添加 `spacelibre-update-v1.json`。流程可重复运行，不覆盖不同内容的清单。发布后核对工作流和实际下载。设置 `SPACELIBRE_TEST_PUBLISHED_UPDATE=1` 后执行 `cargo test --locked --bin spacelibre-termius published_channel` 可用临时缓存验证当前平台的线上下载和试启动。
5. 客户端用内置公钥验签，限定仓库、平台、规范版本号、下载和解压大小，逐项验证 SHA-256，两个程序试启动通过后才将临时目录改名。下次启动复验缓存，遇到损坏的文件则跳过该版本。检查和安装没有读取或提交保险库内容的步骤。

签名公钥保存在 `updates/public-key.txt`。发布私钥由 Windows [DPAPI CurrentUser](https://learn.microsoft.com/en-us/dotnet/api/system.security.cryptography.dataprotectionscope) 保护，文件位于发布账户的 `%LOCALAPPDATA%\spacelibre\release-keys\spacelibre-ssh-v1.dpapi`。需要妥善备份发布账户及其恢复材料，单独复制密钥文件不能保证在另一台机器上解密。不要在已有通道重新初始化密钥。轮换公钥前须用旧密钥签署过渡版本，并确保旧客户端仍有可信的升级路径。
