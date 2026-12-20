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
- 浏览器支持密码与键盘交互认证、终端查找、复制粘贴和 ANSI 导出。导出的明文可能含有敏感信息。浏览器不开放网关本机 Shell、桌面保险库、私钥、代理转发、端口转发、串口或 SFTP。网关账号不等于操作系统账号，也不包含云同步或共同控制同一终端。
- 桌面和浏览器界面提供 22 种语言、23 个选项。管理菜单为中英双语。浏览器中显示的系统 SSH 提示使用网关的语言。远程部署前请验证 HTTPS、来源限制、网络访问控制、日志脱敏和撤权行为。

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
