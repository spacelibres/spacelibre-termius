# 代码与命令速查

[English](reference.md) · **简体中文**

源码版本 `0.0.61`。此页由 `npm run docs:sync` 生成。正式下载版本以 [GitHub Releases](https://github.com/spacelibres/spacelibre-termius/releases/latest) 为准。

## 桌面端与更新

- 22 种语言，23 个本地化选项，6 套配色。
- 语言代码为 `zh-CN`、`zh-TW`、`en`、`ja`、`ko`、`es`、`pt`、`fr`、`de`、`it`、`ru`、`ar`、`hi`、`id`、`vi`、`th`、`tr`、`nl`、`pl`、`fa`、`uk`、`he`、`sv`。
- [更新通道](updates.zh-CN.md)支持 `windows-x64`、`linux-amd64`、`macos-universal`，后台检查间隔约 15 分钟。
- Windows 迁移工具识别的旧版本为 `0.0.17`、`0.0.18`、`0.0.19`、`0.0.23`、`0.0.28`。发布前请检查[签名要求](windows-signing.zh-CN.md)。

## 网关命令

下列内容与 `spacelibre-gateway --help` 一致。省略命令会启动交互菜单。`DIR` 表示网关私有目录。操作步骤和权限边界见[网关指南](web.zh-CN.md)。

```text
spacelibre-gateway [command] [arguments...]
  --help | --version | --ssh-info
  mcp-server [DIR account]
  mcp-list ABSOLUTE_PROGRAM [args...]
  mcp-call TOOL ABSOLUTE_PROGRAM [args...]
  --check-update | --update-status | --auto-update-on | --auto-update-off
  add-user DIR account    (prints a new access token once)
  rotate DIR account      (invalidates previous token)
  disable DIR account
  grant DIR account id label hostname port ssh-username
  revoke DIR account id
  managed-key DIR account id on|off
  portal-admin DIR account on|off
  team DIR account team-name read|write|remove
  totp-enable DIR account
  totp-disable DIR account
  sso-link DIR account verified-email
  sso-unlink DIR account
  audit DIR [account]
  audit-archive DIR days
  inventory DIR account
  --list | --host ssh_ID    (Ansible dynamic inventory via SPACELIBRE_API_URL)
  cloud-list DIR aws|azure|gcp|do [snapshot.json]
  cloud-plan|cloud-sync|cloud-watch DIR provider account ssh-user ID,ID [snapshot.json]
  do-list DIR
  do-grant DIR account droplet-id ssh-user
  aws-list DIR file
  aws-grant DIR file account instance-id ssh-user
  tickets DIR account
  ticket-reply DIR account number < response.txt
  ticket-close DIR account number
  ticket-reopen DIR account number
  ticket-assign DIR account number agent|-
  support-agent DIR account on|off
  support-queue DIR [page]
  support-alerts|support-notify|support-watch DIR
  vanta-tests|vanta-report|vanta-documents|vanta-summary DIR
  vanta-upload DIR document-id file|--summary
  vanta-submit DIR document-id
  ai DIR ollama-model < question.txt
  checkout DIR account
  billing-require DIR account
  billing-reset DIR account
  billing-portal DIR account
  billing-watch DIR account
  billing-sync DIR account sub_id
  billing-off DIR account
  serve DIR [port] [https://external-origin]
  serve-managed DIR [port] [https://external-origin]    (Linux systemd)
  release-hook    (Linux systemd, loopback port 18788)
  mirror-watch    (Linux systemd, verified public downloads)
```

## 网关路由

来自 `web/src/main.rs` 的显式路由。静态资源由默认处理函数提供。

| HTTP 方法 | 路径 | Rust 处理函数 |
| --- | --- | --- |
| GET | `/session` | `upgrade` |
| GET | `/api/v1/version` | `version` |
| POST | `/api/v1/register` | `portal::register` |
| POST | `/api/v1/session` | `remember::http` |
| POST | `/api/v1/quick` | `desktop::quick::http` |
| POST | `/api/v1/quick/launch` | `desktop::quick::launch` |
| POST | `/mcp` | `portal::http` |
| POST | `/api/v1/hosts` | `api::hosts` |
| POST | `/api/v1/inventory` | `api::inventory` |
| POST | `/api/v1/desktop` | `desktop::http` |
| POST | `/api/v1/stripe/webhook` | `billing::webhook` |
| GET | `/saml/status` | `federation::status` |
| GET | `/saml/login` | `federation::login` |
| GET | `/saml/metadata` | `federation::metadata` |
| POST | `/saml/acs` | `federation::acs` |

## 网关服务配置

以下变量按功能分别配置。仅列出名称，敏感值由部署环境提供。用途见[网关指南](web.zh-CN.md)。

- `DIGITALOCEAN_TOKEN`
- `OPENAI_API_KEY`
- `SPACELIBRE_ACCOUNT`
- `SPACELIBRE_API_URL`
- `SPACELIBRE_OTP`
- `SPACELIBRE_RETURN_URL`
- `SPACELIBRE_SUPPORT_TOKEN`
- `SPACELIBRE_SUPPORT_URL`
- `SPACELIBRE_TOKEN`
- `STRIPE_PRICE_ID`
- `STRIPE_SECRET_KEY`
- `STRIPE_WEBHOOK_MODE`
- `STRIPE_WEBHOOK_SECRET`
- `VANTA_ACCESS_TOKEN`
- `VANTA_CLIENT_ID`
- `VANTA_CLIENT_SECRET`

## npm 脚本

以下命令来自 `package.json`。执行前阅读[提交和验证规则](maintenance.zh-CN.md)。

| 命令 | 执行内容 |
| --- | --- |
| `npm run prepare` | `node scripts/install-hooks.mjs` |
| `npm run docs:wiki` | `node scripts/docs.mjs --wiki` |
| `npm run docs:sync` | `node scripts/docs.mjs --write` |
| `npm run docs:check` | `node scripts/docs.mjs` |
| `npm run docs:staged` | `node scripts/docs.mjs --staged` |
| `npm run docs:history` | `node scripts/docs.mjs --history` |
| `npm run publish:update` | `node scripts/release-update.mjs --publish` |
| `npm run test:docs` | `node tests/docs.mjs` |
| `npm run dev` | `vite --host 127.0.0.1` |
| `npm run build` | `tsc --noEmit && vite build && node scripts/icon.mjs` |
| `npm run desktop` | `npm run clean:build -- --cycle desktop` |
| `npm run release` | `npm run clean:build -- --cycle release` |
| `npm run desktop:stage` | `npm run build && cargo build --locked` |
| `npm run release:stage` | `npm run build && cargo build --locked --release` |
| `npm run clean:build` | `rustc --edition=2024 --out-dir output --emit=link=output/retain-build.exe scripts/retain-build.rs && "./output/retain-build.exe"` |
| `npm run postpublish:update` | `npm run clean:build -- --published` |
| `npm run test` | `node tests/profiles.mjs && node tests/ui.mjs` |
| `npm run build:web` | `npm run clean:build -- --cycle build:web` |
| `npm run gateway` | `npm run clean:build -- --cycle gateway` |
| `npm run build:web:stage` | `cargo build --locked --release --lib --target wasm32-unknown-unknown --manifest-path web/Cargo.toml --target-dir web/target && wasm-bindgen --target web --out-dir web/pkg web/target/wasm32-unknown-unknown/release/spacelibre_web.wasm && tsc --noEmit -p web && vite build --config web/vite.config.ts && node web/icons.mjs` |
| `npm run gateway:stage` | `npm run build:web:stage && cargo build --manifest-path web/Cargo.toml --target-dir web/target --release --locked --bin spacelibre-gateway` |
| `npm run test:web` | `node tests/mcp.mjs && node tests/portal.mjs && node tests/web.mjs` |
