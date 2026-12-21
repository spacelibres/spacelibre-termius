# spacelibre SSH Web

浏览器使用 Rust WebAssembly 管理会话和消息，原生网关提供网页、WebSocket 和系统 OpenSSH。网关运行在能访问目标主机的电脑上。客户端只需支持 WebAssembly 与 WebSocket 的现代浏览器。桌面端可独立运行。

## 本机快速开始

1. 确认网关电脑已安装系统 OpenSSH 客户端。Windows 在开始菜单打开 **spacelibre SSH Web**，或双击便携包中的 `spacelibre-gateway.exe`。Ubuntu 在终端运行 `spacelibre-gateway`。macOS 在终端运行 `"/Applications/spacelibre SSH.app/Contents/Helpers/spacelibre-gateway"`。
2. 输入 `1` 新建网关账号，使用小写字母、数字、下划线或短横线，最多 64 个字符。保存只显示一次的访问令牌。每人建立独立账号，不共享令牌。
3. 输入 `2`，依次填写账号、主机标识、显示名称、服务器地址、SSH 端口和远程用户名。主机标识在账号内唯一，例如 `dev`。端口直接回车使用 22。输入 `7` 核对授权。
4. 输入 `3` 并保留窗口。用浏览器打开 [本机登录页](http://127.0.0.1:8787)，输入网关账号和令牌。首次连接前，向管理员独立核对服务器给出的 SHA256 指纹，仅在一致时输入 `yes`，再按提示输入远端密码。若指纹变化，停止连接并联系管理员核查。
5. 用退出按钮关闭自己的终端。管理员可另开管理窗口，输入 `4` 撤销主机、`5` 重发令牌或 `6` 停用账号。重发令牌会恢复已停用的账号。账号授权列表变动会结束该账号的现有连接，需要重新登录。按 Ctrl+C 停止服务。

网关不随安装器自动启动。默认私有目录为 Windows 的 `%LOCALAPPDATA%\spacelibre\gateway` 和 Linux、macOS 的 `~/.local/share/spacelibre/gateway`。目录中保留令牌摘要、明文目标列表及每个用户的已知主机记录。卸载会保留数据。请限制目录权限，只允许网关管理员读写。终端历史可能保留令牌显示内容，使用私有终端，结束后清除其滚动记录。

## 多人远程访问

在独立低权限系统账号下运行网关。以下是 Linux 命令示例，主机名、用户名和公开域名需换成实际值。通过受保护的独立渠道向每位用户分发对应的令牌。不要将令牌放进 URL 或脚本。

```sh
dir="$HOME/.local/share/spacelibre/gateway"
spacelibre-gateway add-user "$dir" alice
spacelibre-gateway grant "$dir" alice dev "Development" dev.example.org 22 maintainer
spacelibre-gateway add-user "$dir" bob
spacelibre-gateway grant "$dir" bob test "Testing" test.example.org 22 qa
spacelibre-gateway serve "$dir" 8787 https://ssh.example.org
```

网关只绑定 `127.0.0.1`。在同一台机器上配置有有效证书的 HTTPS 反向代理，将整个独立站点转给网关，保留浏览器的 Origin，允许 `/session` 的 WebSocket 升级。外部来源必须精确匹配协议、域名和非默认端口，不带路径或结尾斜杠。Caddy 配置示例如下。

```caddyfile
ssh.example.org {
    reverse_proxy 127.0.0.1:8787
}
```

管理员在另一个终端按需执行以下命令。访问令牌遗失时使用 rotate。已知主机记录由管理员在核实密钥变更后维护。

```sh
dir="$HOME/.local/share/spacelibre/gateway"
spacelibre-gateway revoke "$dir" alice dev
spacelibre-gateway rotate "$dir" bob
spacelibre-gateway disable "$dir" alice
```

## 使用边界

- 网关和 HTTPS 代理可接触终端输入和远程口令，必须由可信管理员维护。SSH 连接从网关发起。使用独立远端账号及主机侧权限控制。授权列表只限制首个 SSH 目标，不限制远端 Shell 内的操作。
- 每个账号最多同时登录 4 个浏览器连接，每个连接最多 8 个终端，整个服务最多 64 个 WebSocket 连接。连续 30 分钟没有终端操作或连接满 8 小时会退出。约每 3 秒重新检查授权。断线关闭终端，长任务请在远端使用终端复用器。
- 浏览器支持密码与键盘交互认证、终端查找、复制粘贴和 ANSI 导出。导出的明文可能含有敏感信息。浏览器不开放网关本机 Shell、桌面保险库、私钥、代理转发、端口转发、串口或 SFTP。网关账号与操作系统账号相互独立。协作权限和加密保险库仅适用于同一网关的用户。
- 桌面和浏览器界面提供 22 种语言、23 个选项。管理菜单为中英双语。浏览器中显示的系统 SSH 提示使用网关的语言。远程部署前请验证 HTTPS、来源限制、网络访问控制、日志脱敏和撤权行为。

## 团队权限和共享终端

本机菜单 `8` 设置指定账号在团队中的角色，`7` 列出成员关系。也可以用以下命令操作。每次权限变化后重新登录。

```sh
spacelibre-gateway team "$dir" alice ops write
spacelibre-gateway team "$dir" bob ops read
spacelibre-gateway team "$dir" charlie ops write
spacelibre-gateway team "$dir" charlie ops remove
```

写入成员在自己的 SSH 标签中完成登录后，打开「协作」，选择团队，默认只旁观。勾选「共同操作」将允许该团队的写入成员用发起者的 SSH 身份输入。加入者还必须单独获得相同地址、端口、远程用户名的授权，主机标识可以不同。只读成员不能输入或发起共享。加入者只看到加入后的输出，当前不回放历史屏幕。发起者决定终端尺寸，参与者窗口尺寸不同可能导致全屏程序显示错位。

共享期间，获准成员能看到终端新输出。输入口令、查看敏感文件或交接 SSH 身份前，选择「结束共享」。关闭原标签、发起者离线或撤销其授权会结束共享。连接断开后不保留协作房间。共享只在同一网关进程内生效。

## 个人和团队加密保险库

1. 登录后点盾牌图标，选择「个人」或一个团队。管理员可以在菜单中配置只读或写入权限。主机权限和保险库权限分别管理，团队成员可读该团队的全部保险库条目。
2. 首次写入前复制浏览器生成的 32 字节随机密钥，另存到密码管理器。确认保存密钥后，添加标题和文本，点击「保存」。要共享日志，在终端工具栏点「归档到保险库」，选择团队，解锁、检查并删去敏感内容后保存。不会自动录制终端。每个库的明文 JSON 上限为 60 KiB。
3. 在另一台设备登录同一网关，选中同一保险库并输入密钥。通过其他安全渠道分发团队密钥。网关不会接收密钥或为丢失的密钥提供恢复。关闭面板后需要重新输入密钥。
4. 未编辑时每 5 秒同步一次。并发写入时检查版本号，旧版本会被拒绝。将本地修改另存，再刷新解锁、合并并保存。关闭窗口、切换保险库或退出登录时未保存的修改会丢失。

使用浏览器 Web Crypto 的 AES-256-GCM，加密时绑定库标识和版本号，每次写入生成独立 12 字节随机 IV。管理员可以看到成员、访问时间、数据大小和版本号。该设计要求用户信任交付客户端代码的服务及终端设备。服务器回滚、恶意修改网页代码和已经下载的数据不在保护范围内。移除成员无法收回已有密钥和副本。换密钥时建立新团队、仅授权保留的成员，并在新库中重新保存必要内容。桌面 DPAPI 或钥匙串保险库、已保存 SSH 凭据不会上传。

## 动态口令、登录代理和审计

- 在本机受保护的终端选择菜单 `9` 或运行 `spacelibre-gateway totp-enable "$dir" alice`。将输出的私密 otpauth URI 导入验证器。登录时输入 6 位 TOTP。每 30 秒仅接受当前时间步的验证码，每步最多 5 次，成功后不能重用。需要校准系统时间。丢失设备由本机管理员用菜单 `10` 停用并重新绑定。账号文件含可恢复的验证器种子，需限制文件访问权限。
- 菜单 `11`、`spacelibre-gateway audit "$dir"` 或 `spacelibre-gateway audit "$dir" alice` 可查看全局或单一账号作为操作人的记录。管理员操作显示为 `@admin`。私有目录中的 `audit.jsonl` 记录 Unix 秒、操作人、操作和资源，涵盖登录、授权、打开终端请求、共享、API 和保险库读写。记录请求不代表远端认证成功。不会记录终端内容、访问令牌或密钥。存储管理员可改写文件，生产环境需独立转存和轮转。
- 已部署 SAML 服务提供方的环境可采用受信反向代理。使用独立 HTTPS 域名，在网关私有目录中新建 `sso.json`，包含字符串 `proxy_secret`（至少 32 个字符，使用随机生成的独立秘密）和 `domains`（例如 `["example.org"]`，精确匹配）。用 `spacelibre-gateway sso-link "$dir" alice alice@example.org` 绑定已有账号。绑定后拒绝该账号的令牌登录。通过代理后在登录页填账号、留空令牌，若启用了 TOTP 则照常填写。用 `sso-unlink` 恢复令牌登录并轮换令牌。
- **代理负责验证身份**。由可信服务提供方验证 SAML 签名、接收方、时效、重放及已验证邮箱。代理必须删除用户传入的 `X-Spacelibre-Proxy`、`X-Spacelibre-Email`，并且只在通过验证后向 WebSocket 升级及 API 请求注入网关共享秘密和真实邮箱。禁止将秘密返回浏览器或写入日志。普通的转发配置不会启用此功能。网关不直接解析 SAML XML。身份提供方注销后，已有连接需要在网关撤权或断开。

## API Bridge 和 Ansible

在网关站点对 `/api/v1/hosts` 或 `/api/v1/inventory` 发送 JSON POST，字段为 `account`、`token`、可选的 `otp`。仅返回当前账号可访问的目标及其 SSH 用户名、端口。SSO 需要经过同一受信代理。避免将凭据写入 URL、脚本、日志。接口不执行远程命令。

管理员可运行 `spacelibre-gateway inventory "$dir" alice > inventory.json` 生成 Ansible 动态清单脚本的 JSON 输出。Ansible 通过控制节点自身的 SSH 凭据连接。不要将此 JSON 当成带密钥的配置文件分发给他人。

手机浏览器可将 HTTPS 页面添加到主屏幕，使用触控方向键、Tab、Esc 和 Ctrl+C。保持在线。当前提供移动网页，尚无独立的 iOS 或 Android 安装包。

## 开发和测试

在仓库根目录使用 Node.js 24、Rust 稳定版及与锁文件匹配的 wasm-bindgen CLI。

```sh
npm ci
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.129 --locked
npm run gateway
npm run test:web
```

构建将 `web/dist` 嵌入 `web/target/release/spacelibre-gateway`（Windows 带 .exe）。仅部署静态文件无法建立 SSH。自动验证需要 Chrome、Python 和 Paramiko，使用临时目录和回环 SSH 服务。
