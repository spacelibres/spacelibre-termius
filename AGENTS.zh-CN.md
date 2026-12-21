# spacelibre SSH 工程规则

[English](AGENTS.md) · **简体中文** · [中文 Wiki](https://github.com/spacelibres/spacelibre-termius/wiki/Home-zh-CN) · [下载](https://github.com/spacelibres/spacelibre-termius/releases/latest)

适用于本仓库所有提交。开始前检查 Git 状态、当前版本、相关实现、测试和文档。保留其他人的未提交修改。

## 实现语言

新增代码使用 Rust，应用层其他语言仅限 WASM 客户端必需的浏览器绑定与渲染。桌面引擎、SSH、SFTP、账号管理、MCP、Webhook、部署逻辑和升级器均用 Rust 实现。已有 WebView、移动启动器、测试与构建文件属于待迁移范围，不能扩展为新服务或随包引入解释器。通过源码检查后仍需审查原有文件内部的变动。详见[维护指南](docs/maintenance.zh-CN.md)。

## 每次提交前

1. 以实际运行行为为准，按[维护指南](docs/maintenance.zh-CN.md)更新受影响的用户说明、配置、参数、限制和测试。每个受影响模块都要同步。英文为默认入口，须同步对应的 `.zh-CN.md`。只改版本号、自动速查页或变更日志不能替代模块说明。
2. 一个可验证的里程碑对应一次提交。补丁号恰好加 1，同时更新两套 Cargo 清单及锁文件、npm 清单和锁文件。按北京时间在 `CHANGELOG.md` 和 `CHANGELOG.zh-CN.md` 顶部各新增一条，写明实际变化，在英文 `### Verification` 和中文 `### 验证` 下记录验证结果和未覆盖项。保留历史记录。
3. 运行 `npm run docs:sync` 并复核差异。运行针对性测试和 `npm run test:docs`，Windows 完整验证使用 `./scripts/verify.ps1 -Release -Pending`。不能把尚未执行或失败的检查写成已通过。
4. 按路径暂存同一里程碑的源码、测试、文档和版本文件。执行 `git diff --cached --check`、`npm run docs:staged`，阅读实际暂存差异。修复检查失败的原因，禁止跳过本地钩子或用无关文字满足检查。
5. 提交后创建同版本带注释标签，运行 `node scripts/history.mjs` 和 `npm run docs:history`。按授权原子推送提交与标签。不得重写已发布历史。源码标签和可下载正式版分别核对。有正式发布授权时在发布机按[更新指南](docs/updates.zh-CN.md)执行签名与发布，检查 Latest、发布事件和旧客户端升级结果。仅有标签或构建产物时，不得报告用户已能升级。

## 产品和发布

- 视觉开发按 spacelibre VI 技能和 [VI 版本源](https://github.com/spacelibres/vi) 执行，使用官方 SVG、完整色板角色、连续轨道构图与规范字体，检查输出。全彩行星随辅助色变化。单色标志的行星、轨道和完整字标保持同一原色。
- 新增界面文案必须覆盖 22 种语言、23 个本地化选项，并验证从右至左布局。修改平台行为时注明桌面端、网关、浏览器和移动端的适用范围。
- 保持 SSH 主机验证、更新验签及发布者验证。不得提交密钥、令牌、用户数据、构建目录或安装二进制。Windows 发布遵循[签名说明](docs/windows-signing.zh-CN.md)，更新遵循[更新指南](docs/updates.zh-CN.md)。未实测的平台与外部服务如实记录。
