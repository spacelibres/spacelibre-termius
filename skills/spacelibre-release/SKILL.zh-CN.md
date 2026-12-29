---
name: spacelibre-release
description: 维护 spacelibre SSH 的版本、GitHub 发布、更新签名、安装包和网站 Webhook 部署。
---

# spacelibre-release

[English](SKILL.md)

遵循[项目规则](https://github.com/spacelibres/spacelibre-termius/blob/main/AGENTS.zh-CN.md)、[测试流程](https://github.com/spacelibres/spacelibre-termius/blob/main/docs/maintenance.zh-CN.md)和[更新指南](https://github.com/spacelibres/spacelibre-termius/blob/main/docs/updates.zh-CN.md)。核对检出路径与版本。每个验证里程碑同步双语、测试、版本与依赖锁，保留附注标签。集成失败时暂停二进制发布。

- 每轮编译结束必须清理。手工运行 Cargo 或中断后执行 `npm run clean:build`。遇到占用时等待后重试，检查只剩最新成功的交付物。移除临时测试程序。
- Windows 发布验证结束后，打包前检查桌面、网关和 WASM 文件。通过 `npm run publish:update` 发布后保留最新一套发行包。验证 `npm run clean:build` 可重复执行。不要清理链接工作区和已安装的回滚文件。
- 从 v0.0.58 起，使用隔离配置连续三次关闭并重新打开空闲窗口，比较进程号与 WebView2 句柄。验证彻底退出、关闭偏好及单独的后台预加载，测试不修改用户的登录启动设置。分开报告冷启动和托盘唤回。
- 从 v0.0.57 起，用全新的 Windows 配置测试交互式安装。分开记录到达完成页、点击完成到工作区显示的耗时。核实勾选运行会复用隐藏界面，取消勾选后进程退出且未打开保险库，静默安装跳过预加载。在有 WebView2 的环境运行 `cargo test --locked --test install_start -- --ignored`。
- 从 v0.0.56 起，用已有的 Windows 开始菜单快捷方式验证升级。缓存新版显示界面后，对照签名清单核验安装目录的桌面程序摘要，检查上一版备份并记录两次直接启动耗时，确认没有启动网关监听。隔离验证文件占用和停用更新。
- 核对安装包工作流和集成测试对应的提交。使用授权签名机发布，按原公钥验签并检查安装包、便携版摘要、Latest 和旧版客户端升级。区分更新签名与系统发布者信任。
- 确认 GitHub 发布事件通过 HTTPS 返回 202。核对 https://termius.spacelibre.cn 的 `/api/v1/version` 和 MCP app_info。在指定主机检查三个 systemd 服务与签名渠道状态。Webhook 只通知刷新。验签通过且会话空闲后才切换。保留账号、信任记录、管理员入口和上一版验证过的程序。
- 0.0.45 起，核对网站下载页、mirror-watch 和 HTTPS /releases/spacelibre-update-v1.json。逐个平台点击下载，核对保存的文件名和扩展名。按签名清单逐个检查公开文件，通过隔离缓存模拟 GitHub 故障，检查同步期间旧清单仍可用。镜像不能以自身为上游。
- 0.0.44 起，使用不同的 systemd 账号分别运行 Rust 的 release-hook 与 serve-managed。替换 root 持有的引导程序前先核验，只有接收器可读密钥。迁移服务前确认没有活动会话。对暂存索引执行 Rust 源码检查。
- 0.0.43 起，SPACELIBRE_HEADLESS_GATEWAY=1 仅用于有专属缓存的独立 Linux 网关。核验所有签名文件和运行中的网关。旧版更新器迁移时需要 GTK 与 WebKit。
- 异常时逐项排查 DNS、TLS、来源、事件签名、清单、下载、版本探测和启动。校验失败停止操作，不能降低信任策略或覆盖无关站点。

分别报告源码、已发布附件、线上网站版本和实测升级结果。
