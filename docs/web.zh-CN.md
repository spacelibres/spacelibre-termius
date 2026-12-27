# spacelibre SSH Web

[English](web.md) · **简体中文** · [中文 Wiki](https://github.com/spacelibres/spacelibre-termius/wiki/Home-zh-CN) · [下载](https://github.com/spacelibres/spacelibre-termius/releases/latest)

浏览器使用 Rust WebAssembly 管理会话和消息，原生网关提供网页、WebSocket 和系统 OpenSSH。网关运行在能访问目标主机的电脑上。客户端只需支持 WebAssembly 与 WebSocket 的现代浏览器。桌面端可独立运行。

运行 `spacelibre-gateway --help` 查看命令和参数，用 `spacelibre-gateway --version` 查看实际生效版本。[命令和接口速查](reference.zh-CN.md)列出命令、网关路由和配置变量。[更新指南](updates.zh-CN.md)说明如何检查更新与安排重启。管理菜单和一次性管理命令不会启动后台下载。

桌面安装不会启动 Web 网关。桌面端首次后台检查更新的两秒延迟不适用于 `serve`。托管网关仍按 Webhook 通知和会话空闲策略切换。两种网关模式的发布验证见[更新指南](updates.zh-CN.md)。

[Linux 部署](updates.zh-CN.md)通过 `spacelibre-gateway release-hook` 接收签名通知，使用 `spacelibre-gateway serve-managed DIR [port] [https://external-origin]` 提供可自动重启的网页与 MCP 网关。使用正式构建并由 systemd 管理。仅独立接收进程在回环端口 18788 上提供 `POST /hooks/github`。原 `serve` 仍需手动重启切换。

## 设备同步

### 个人同步与密码恢复

1. 在可信电脑打开「设备同步」，点击「个人同步」并确认范围。未绑定的电脑自动创建个人空间，已有个人空间直接沿用。新安装的客户端只打开面板不会注册或上传。团队配对独立管理。
2. 点「复制登录信息」，把完整的 `sl1:账号.密码` 存入密码管理器。客户端随机生成账号和密码，输入框默认遮盖，一分钟或离开页面后关闭。只有主动点击才复制，用完请清空剪贴板。绑定期间可点「同步账号和密码」再次获取。持有这串信息的人可恢复已保存的密码，切勿发给网站、管理员或客服。
3. 新电脑在未绑定状态将整串粘贴到「同步账号和密码」，点「在本机恢复」。一次登录即可添加缺少的 SSH 配置，并用新电脑的系统保护机制重新保存密码。已存在的相同地址、用户名和端口不会被覆盖。新电脑默认不上传自己的主机，需要时另行开启「个人同步」。以后点「在本机恢复」可补充新增主机。如需停止原有配对，请先保存相应的登录信息。
4. 「快捷登录」另行生成短时密码并打开浏览器。个人同步的合规公网主机无需管理员审批即可在 Web SSH 中连接，原有待审批请求会自动撤下。已有管理员决定、内网、无法解析的域名和团队主机仍按原权限处理。网页保留 SSH 指纹和远端认证，不接收桌面解密密钥。网关仍会处理用户在网页终端中输入的内容。

**保存范围。** 网关可读取名称、地址、用户名、端口、请求历史、IP 和系统类别。Rust 桌面端只为地址、端口和用户名完全匹配的主机解开系统保护的已保存密码，在本机用 AES-256-GCM 重新加密，每条记录使用新的 96 位随机数，并认证主机字段。客户端从随机生成的 256 位密码通过不同用途的 HMAC-SHA-256 分别派生加密密钥和登录凭证。服务端保存凭证摘要和加密记录。客户端用系统保护机制在 `device.bin` 中保存登录信息及设备票据。不上传私钥、指纹信任记录、代理、隧道、命令、SSH 配置文件或未保存的交互密码。恢复后为普通直连 SSH 配置，请在各台电脑分别核对别名与主机指纹。

**更新和删除。** 已启用上传的桌面端解锁后每 15 秒检查变化。按地址、区分大小写的用户名和端口合并，上限 100 个目标和最近 300 次请求，同一目标以最后上传的变更为准。本机删除主机保留远端副本。移除已保存密码并同步会更新对应记录。切换到「仅同步主机资料和历史记录」中的同步选项会停止密码上传，保留旧备份。「删除 · 加密备份」删除服务器上的加密记录，使个人登录信息失效并取消自助公网访问，保留主机资料和独立审批的授权。网页「清除同步数据」会删除整个个人空间。「停止同步」撤销本设备和该空间的快捷浏览器会话。备份可保留至空间闲置 180 天。网页换机恢复码不能解密备份，同时丢失登录信息和所有绑定电脑将无法恢复密码。

**接口与测试。** 桌面 JSON 接口新增 `personal`（登录凭证、显式开通标志、变更的密文记录）、`personal_login`（账号、登录凭证、系统类别）和 `personal_remove`（登录凭证）。写入必须持有有效的个人设备票据，每条编码后密文最多 4096 字节。公网域名的所有解析结果都必须符合公网要求。网关在连接时重新检查，把验证后的数字地址交给 OpenSSH，原始目标作为主机密钥别名。特殊用途、本机和混合解析的地址无法自助连接。每分钟单空间最多发起 24 次、同一目标 IP 32 次、整个网关 2048 次个人连接。部署时应保留网络出站策略。Rust 测试覆盖篡改、登录隔离、换机、地址过滤与删除。浏览器测试验证审批状态变化，不连接公网 SSH 主机。

### 网页快捷登录和资料同步

1. 在可信桌面端点「设备同步」→「快捷登录」。默认浏览器自动提交隐藏的 16 位一次性密码，直接进入这台电脑对应的[网页工作区](https://termius.spacelibre.cn/quick)。无需复制、粘贴或再点登录。若启动受阻，可展开「一次性密码」，在 5 分钟内到该页面手动输入尚未使用的密码。仅同步资料的已连接设备再次进入同步页会直接打开浏览器。换浏览器或到期后，在客户端点「快捷登录」生成新密码。每个空间只接受最新的未使用密码。
2. 点「自动同步全部 SSH 主机」，同步当前、以后新增及修改的已保存 SSH 主机和连接请求历史。客户端会记住选择。需要限制范围时勾选指定主机再点「同步所选主机」，也可全不勾选后提交。网关能读取同步记录，不上传私钥、密码、命令或终端内容。已解锁桌面每 15 秒、打开的网页列表每 10 秒刷新。最多保留 100 个地址和最近 300 条请求，按地址、用户、端口合并，按请求 ID 去重。本地删除不联动服务器。
3. 在网页 PC 个人空间点「换机恢复码」。87 位恢复码显示 1 分钟，请私下保存。持有人可访问、修改和清除同步记录。生成新码后旧码失效，已登录会话仍然有效。换浏览器时在快捷登录框粘贴完整恢复码。新电脑也可在未配对或空白的客户端展开「换机恢复码」，选择「导入主机」。核对恢复的列表后通过「添加主机」写入本地保险库。恢复时不会上传新电脑的主机。不能凭 IP 或系统找回记录。0.0.48 的个人空间只在内存中，服务重启后需从原电脑重新同步一次。
4. 「退出登录」结束当前浏览器对应的登录。在共享电脑上同时使用 Web SSH 和快捷登录后，请分别退出。「停止同步」撤销该电脑及该空间所有快捷浏览器登录。请先保存恢复码，最后一台电脑停止且没有恢复码和个人加密备份时会删除个人空间。个人空间「清除同步数据」会删除整个空间并使其所有设备与恢复码失效。本地保险库不受影响。

点击「快捷登录」时，Rust 在 `127.0.0.1` 绑定系统分配的临时端口。桌面端通过已认证请求登记密码摘要和可选的 `port`。默认浏览器打开随机本机路径，60 秒内仅允许一次有效访问。页面替换浏览历史中的临时路径，只在表单正文中把密码提交给 `https://termius.spacelibre.cn/api/v1/quick/launch`。网关核对本机来源和登记端口，自动提交与手动登录共用一次性密码，成功后设置 HttpOnly 同步会话 Cookie 并跳转到 `/quick`。兑换失败不会设置 Cookie。密码不会写入网址或剪贴板。不要分享临时地址。请启用 JavaScript 和 Cookie。没有登记端口的旧客户端仍可手动登录。移动端和独立打开的网页可恢复已有会话或手动登录。恢复码和个人同步账号不会自动提交。

快捷登录成功后隐藏登录插图，主机工作区铺满窗口。「主机」按行展开单台主机的请求，「连接历史」按时间查看所有主机的最近请求。两个视图都可按名称、地址或用户筛选。桌面表头固定、列表单独滚动，窄屏自动分行。布局测试覆盖 13 台主机、31 条请求、明暗主题和移动端从右至左布局。

### 网页 SSH 和会话

[快捷登录](https://termius.spacelibre.cn/quick)后，点顶部「Web SSH」直接打开工作区，或点主机行的「Web SSH」直接连接。无需再填写网站账号和令牌。会话有效时刷新 `/quick#ssh` 可恢复工作区。输入远端 SSH 凭据前请核对主机指纹。锁形图标表示缺少主机授权。点「设备同步」可返回，点「账号」可主动进入独立账号流程。在快捷终端退出会撤销该浏览器的快捷会话。

Rust 网关收到同源 `/session` WebSocket 首帧 `{"quick":true,"live":true}` 后验证浏览器 Cookie。已登录的常规账号若与配对账号相同，可直接复用。个人空间没有匹配的 PC 授权、且至少有一条书签与已登录账号的授权匹配时，也会复用该账号，进入常规工作区，独立退出并记录历史。其他情况只开放终端。普通配对成员可使用已有主机授权。管理员、支持人员、TOTP、SSO 和托管密钥账号仍需通过相应账号认证才能使用其授权。单独的快捷会话不能操作团队、门户、助手、保险库或支持工单。网关在每次连接前和每隔 3 秒复核快捷会话、配对关系和有效授权，通过 `grants` 消息在原连接上更新仅限终端的客户端。旧版首帧 `{"quick":true}` 仍使用固定列表，失去一项授权会断开整个连接。快捷会话过期或失效时会关闭整个连接。终端请求记入相应空间或账号的历史。

#### 网页申请和审批主机授权

1. 在「设备同步」主机行或 Web SSH 侧栏带锁的主机旁点「申请授权」，确认 SSH 用户名、地址和端口。等待期间可以取消申请，也可以继续操作其他终端。
2. 管理员打开[管理员入口](https://termius.spacelibre.cn/?account) →「主机授权」查看申请。列表可见时每 5 秒和重新获得焦点时自动检查，也可以点「刷新」立即检查。独立核实申请人，核对 PC ID 或配对账号和准确的目标，点「授权」或「拒绝」。IP 和操作系统只作参考，不能仅凭主机名称授权。列表中已批准的网页授权可点「撤销」。
3. 申请人留在 Web SSH，批准后选择主机即可连接。收到审批结果不会自动发起 SSH 连接。「设备同步」每 10 秒和重新获得焦点时检查一次，批准后也可点「连接」。拒绝或撤销后先确认原因再重新申请。要移除本空间的网页授权，可点「撤销」。连接时仍需核验主机指纹并完成 SSH 认证。
4. 如果你自己就是管理员，在同一浏览器从「设备同步」底部打开「管理员入口」，通过管理员身份认证后切回 Web SSH 或「设备同步」，点「授权并连接」并确认准确的目标。Web SSH 最多等待 12 秒，匹配到对应授权后打开终端。如果超时，待主机出现后可手动选择。网关每次都会重新验证管理员会话。仅有快捷登录密码或恢复码不能批准授权。

个人空间和普通配对成员可申请自己已同步的主机。网页审批只对该同步空间生效。既有账号授权、托管密钥、SSO、TOTP 和特权账号规则保持独立。Web SSH 在下一次检查时应用变更，通常不超过 3 秒。撤销或变更授权目标只结束该目标的终端，其他终端继续运行。自动检查不会延长 30 分钟空闲或 8 小时会话时限。相同目标的手工文件授权或账号授权须独立管理。

有可申请的带锁主机时，Web SSH 在切回页面时及页面可见期间每 15 秒用 `/api/v1/quick` 的 `host_role` 检查管理员会话，返回 `operator` 标志和当前快捷会话的 `binding`。网页在后续快捷操作的 `X-Sync-View` 请求头中携带此标识。标识不匹配时返回 HTTP 409，防止旧标签页误操作另一会话中的主机。该标识不能用于登录。

同源 `/api/v1/quick` 接受 JSON 操作 `host_request`、仅管理员可用的 `host_allow`（均传完全匹配已保存主机的 `host`）和 `host_cancel`（传申请 `id`）。提交时不能自选角色或目标 ID。管理员门户使用 `host_inbox`（offset 偏移量，每页 16 条）、`host_approve`、`host_decline`、`host_revoke`（`resource` 为申请 ID）。网关将审批状态保存在私有空间中，`host-inbox.json` 索引最多 8192 条。每个空间最多 100 条审批记录，其中待审批上限 16 条。待审批、已拒绝、已撤销记录 7 天后失效。已授权记录持续到撤回、撤销、空间删除或过期。请保护好恢复码和网关备份。浏览器和 Rust 测试覆盖取消、拒绝、重复与过期申请、阻止自行审批、双浏览器审批、直接授权、回环 SSH 以及在线撤销。

#### 可选的手工 PC 授权

维护已有手工授权时，Web SSH 的 32 位十六进制 PC ID 仅标识该空间，不能用来登录。管理员独立核实申请人与目标后，在网关私有数据目录原子写入仅服务账号可读的 `quick-grants-<PC ID>.json`。单台目标的文件示例

```json
[{"id":"dev","name":"Dev","user":"alice","address":"dev.example.org","port":22}]
```

最多 100 条合法目标，ID 唯一。仅允许已同步且与授权地址（忽略大小写）、用户名和端口匹配的主机。移除对应条目或文件即可撤销。支持在线更新的客户端在下一次检查时应用有效变更。清空个人空间再创建会生成新 ID，过期授权文件需另行清理。恢复码可以恢复该空间以及已批准的目标访问权限，请按登录凭据保管。手工文件授权不传输 SSH 密码、密钥或主机信任记录。`desktop::quick`、`tests/portal.mjs` 和 `tests/web.mjs` 覆盖两个入口、刷新、退出、权限隔离、地址匹配、撤销、手机从右到左布局和真实回环 SSH 连接。

网站通过仅限当前主机的 HttpOnly、SameSite=Strict Cookie 分别保存同步与账号登录。HTTPS 使用 Secure 和 `__Host-` 前缀，明文 HTTP 仅限回环开发。浏览器登录最长 30 天，管理员、客服、启用 TOTP 或托管密钥的网关账号最长 8 小时。SSO 仍遵循身份提供方策略。服务器检查过期、退出、账号停用、成员变更和令牌轮换。刷新可恢复登录，原终端不会恢复。SSH 连接自身的空闲及总时长限制见下文。

Rust 接口要求严格同源 JSON POST，最大 4096 字节。`/api/v1/session` 支持 login（account、token、otp）、resume、logout。`/api/v1/quick` 支持 login（password）、resume、records、recovery、clear、logout。Cookie 凭据不交给网页脚本。桌面 quick 提交密码摘要和操作系统类别，服务器从请求读取来源 IP。restore 携带恢复码、系统和新的设备凭证。网关私有目录以 JSON 保存凭证摘要和记录，请保护目录和备份。每个范围最多 8 个浏览器登录，个人空间最多 8 台电脑，超限替换最早的凭证。个人设备凭证有效 180 天。个人数据 180 天没有写入后不可访问，分配空间时清理。最多 4096 个空间、512 个待用快捷密码，每进程每小时最多创建 256 个空间，每 IP 最多 16 个。`desktop::quick`、`remember`、`link::`、`tests/portal.mjs` 和 `tests/web.mjs` 覆盖持久化、恢复、凭证隔离、退出、账号变更、拒绝未授权主机及授权回环 SSH。

### 可选账号配对

需要长期账号时，先保存恢复码并停止个人同步，再展开「配对桌面端」点「生成密码」，从已登录的门户批准。桌面端仅连接 **https://termius.spacelibre.cn**。Windows Hello 只用于本机解锁。移动浏览器可使用两种流程，移动启动器不生成密码。

- 客户端用随机私密凭证发起握手。设备信息只提交操作系统类别，网关从请求取得出口 IP，两端均显示这两项。IP 可能属于 VPN、代理或 NAT。系统由客户端自报。两项信息都不用于授予访问权。只批准自己的设备。16 位一次性密码 5 分钟内有效，网关重启会清除等待中的请求。原客户端每 3 秒查询一次，只有它能领取一次授权。
- 新配对替换该账号的上一台桌面端，有效期最长 30 天。客户端在本地保险库旁的 `device.bin` 加密保存授权和已确认的选择，启动解锁后自动恢复。客户端未锁定时每 15 秒刷新，网页弹窗打开时每 10 秒刷新，不延长空闲登录。失败时重试或重新生成密码。过期、令牌轮换或授权变更后需重新配对。仅退出网页不会撤销配对。
- 配对读取网站现有授权和个人同步记录。开启自动同步或同步所选主机时上传获准的 SSH 主机的名称、地址、配置生效的用户名与端口、连接请求标识和时间。网关可读取这些记录，和端到端加密文本保险库分开保存。不复制密钥、SSH 密码、信任记录、终端内容、代理、跳板、配置文件或命令。两端解析别名和访问内网的条件可能不同，请分别检查目标和主机指纹。
- 按地址（忽略大小写）、用户名（区分大小写）、端口合并。优先显示授权名称，否则保留最近上传的名字。保留本机已有配置与凭据。桌面「添加主机」保存普通 SSH 配置。网页仅管理员可以将个人记录转为网关目标，需核对预填表单，填写唯一 ID 并确认。修改后重新登录并配对。普通成员同步不能增加授权。
- 每个账号最多保存 100 个个人地址和最近 300 条 SSH 请求，记录不代表登录成功。桌面历史按已保存的主机 ID 归属，可能包括编辑主机前的请求。网站独立记录网页 SSH 请求。未保存的快捷连接不参与同步。仅同步所选主机时，更改主机后需重新勾选。取消勾选并提交可停止后续上传。删除不联动。「停止同步」撤销配对、保留记录。「清除同步数据」还会删除同步副本，保留本机数据、网关授权和审计。如桌面无法联网，请从网站撤销。
- Rust 接口 `POST /api/v1/desktop` 接受不超过 512 KiB 的桌面 JSON，begin、poll、cancel 使用桌面专有凭证，sync、stop 使用限权令牌。拒绝带 Origin 的请求。网页操作走已登录的 WebSocket。待配对请求总数上限 512，每 IP 上限 16。保持回环后端私有，线上域名由 [Caddy](https://caddyserver.com/docs/caddyfile/directives/reverse_proxy#defaults) 写入单个 X-Forwarded-For 地址。本机直连测试取套接字地址。握手 IP 和系统随设备票据和快捷空间保存。个人记录单独存放，请保护数据目录和备份。
- 构建两端后运行网关 `desktop::tests`、桌面 `link::`、`npm test` 和 `node tests/portal.mjs`。使用临时账号验证伪造 IP、重放、选择授权、合并、凭证变更、隔离和清除。生产配对只使用明确获准的账号。

## 下载和终端剪贴板

下载链接明确指定版本、平台和扩展名，深色模式下的门户导航及登录链接使用当前主题的前景色。无需账号即可打开[下载页](https://termius.spacelibre.cn/downloads)，查看六种平台文件、大小和完整 SHA-256。Android 为预览版，iOS 压缩包用于 ARM64 模拟器。WASM 客户端仅接受固定文件名与规范版本号。[镜像服务](updates.zh-CN.md)独立提供目录。自建门户的下载链接也指向此托管下载页。

在终端内选中文本后单击鼠标右键即可复制，成功后自动清除选区。再次右键粘贴纯文本，多行内容仍需确认。Shift 加右键、触屏和使用鼠标跟踪的程序保持原有行为。仅向可信站点授予剪贴板权限，不支持剪贴板时可使用原生菜单。只读访客可复制，输入须获控制权限。粘贴前请核对广播目标。

## 托管登录与注册

打开[网页门户](https://termius.spacelibre.cn)。移动端预填该地址，连接前可以修改。网站不读取桌面保险库。使用小写账号及管理员签发的 15 分钟邀请码注册，离开结果页前请私密保存访问令牌。邀请码限指定名称单次使用，签发人的权限也必须保持一致。使用账号、令牌及可选 TOTP 登录。新用户默认没有主机或团队授权。

首位管理员通过私有网关目录下的 `spacelibre-gateway add-user DIR operator` 和 `spacelibre-gateway portal-admin DIR operator on` 建立。保护一次性输出。只有服务端命令行可以授予和移除该角色。通过用户管理或命令行配置管理员可用的可信主机和可写团队。使用 `portal-admin DIR operator off` 取消管理权限。托管环境下使用服务身份并设置正确的家目录和数据目录后执行账号命令。

**首台主机与团队**。在「用户管理」选择新增主机，输入唯一 ID、名称、已核验的主机名或 IP、端口与 SSH 用户名。选择新建分组可创建管理员有写权限的团队。新 ID 仅使用小写字母、数字、下划线或连字符。不能接管现有团队或已有保险库数据的团队名。上述变更影响管理员自身授权，现有连接和 MCP 令牌会失效，需要重新登录。请先完成正在进行的工作。添加目标不会自动连接，也不会导入私钥。首次连接请独立核验 SSH 指纹。

选择成员并提交主机与团队查询即可查看已授权的主机 ID 和团队角色。删除目录主机前先撤销对应的成员授权并移除受管身份绑定。同步目标请通过云管理维护。仍可使用命令行配置。仅向有权通过网关访问网络目标的人员授予门户管理权限。

「用户管理」每页列出 25 个账号。按名称邀请或取消邀请，重新签发会替换旧邀请码。选择非管理员账号后，确认主机授权、按 ID 撤权、团队只读或读写权限、移除成员或停用账号。管理员可分配自己有权使用的主机定义和可写团队，不复制私钥和受管密钥绑定。受影响的连接在复核时结束。命令行轮换令牌可重新启用账号。成员操作不能修改管理员账号。SSH 授权允许操作远端终端，还应在远端配置最小权限。

注册使用同源 `POST /api/v1/register`。管理和 MCP 操作使用已认证 WebSocket。通过 `GET /api/v1/version` 查看部署版本。详见[部署说明](updates.zh-CN.md)和[技能目录](https://github.com/spacelibres/spacelibre-termius/tree/main/skills)。

## 托管 MCP 接入

1. 登录后打开 MCP，签发独立的 Bearer 令牌，有效期一小时。重新签发会替换旧令牌，选择撤销可以移除。每次请求均核对账号启用状态与账号指纹。
2. 在可信客户端配置 [Streamable HTTP](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/streamable-http) 地址 `https://termius.spacelibre.cn/mcp`，令牌从私有存储读取。不要将登录令牌、邀请码或 SSH 口令交给工具。接口为无状态 POST/JSON，请求上限 4 KiB，拒绝跨站浏览器来源，不提供 SSE、OAuth 登录或远程命令工具。支持旧版初始化和 2026-07-28 逐请求元数据。新协议须让版本、方法和工具名请求头与正文一致。
3. 以空对象调用 `app_info`、`ssh_engine` 或 `host_inventory`，结果仅反映网关和签发账号可用的主机。撤销后确认旧令牌返回 401。审计不记录令牌值或工具返回的内容。

## 本机 MCP 标准输入输出

在私密终端使用原生网关。浏览器、移动壳和 WASM 不启动子进程。这些命令不开启网络监听。服务端仅提供工具，支持 [MCP stdio](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/stdio) 的 2026-07-28 逐请求元数据，以及 2025-11-25、2025-06-18 和 2025-03-26 初始化握手。

使用支持 JSON 服务端配置的 MCP 宿主时，将示例中的路径改为网关绝对路径。

```json
{"mcpServers":{"spacelibre":{"command":"/usr/bin/spacelibre-gateway","args":["mcp-server"]}}}
```

- `spacelibre-gateway mcp-server` 提供 `app_info` 和 `ssh_engine`，参数均为空对象。后者执行固定的本机诊断，也可使用 `spacelibre-gateway --ssh-info`。两者均不连接主机、不执行远端命令、不访问远端文件、不读取桌面保险库。
- 只有打算披露主机授权清单的管理员才应使用 `spacelibre-gateway mcp-server DIR account`。该模式增加单一固定本地账户的 `host_inventory`。每次调用都重新核对账户，返回主机 ID、名称、地址、端口和用户名。所连接的 MCP 宿主无需交互登录即可读取这些元数据。配置中不要放令牌、口令或密钥。请勿共享网关目录。
- `mcp-list` 和 `mcp-call` 启动操作者指定的本地程序。必须使用可信可执行文件的绝对路径，Windows 需使用 EXE，路径后可传入参数。每次调用前先检查工具。即使客户端只传递选定的系统环境变量，子进程仍有当前系统账户的权限。工具返回内容不可信，客户端不会自动执行返回的指令。本机客户端只支持 stdio，托管 HTTP 服务端单独提供。没有远端 Shell 工具。

在 Windows PowerShell 本机联调两端。

```powershell
$g = (Get-Command spacelibre-gateway.exe).Source
& $g mcp-list $g mcp-server
'{}' | & $g mcp-call ssh_engine $g mcp-server
```

在 Linux 或 macOS 请将路径改为已安装的二进制文件。

```sh
g=/usr/bin/spacelibre-gateway
"$g" mcp-list "$g" mcp-server
printf '%s\n' '{}' | "$g" mcp-call app_info "$g" mcp-server
```

调用时从标准输入传入一行 JSON 对象，标准输出仅有 JSON。客户端限制为 30 秒、64 页工具、累计接收 8 MiB、每行 1 MiB。工具报错时返回非零退出码。需要凭据时请使用可信服务端自己的本地受保护存储。

## 共享会话交付

房间列表通过 `joined` 表示当前连接是否仍在订阅。慢监听者被移除后失去控制权，下一次成功轮询时退出旧画面，正常间隔为 2.5 秒。轮询失败也会关闭观看界面。重新加入后只能看到新输出，不会自动重放。网关 WebSocket 登录、定期撤权核对、审计和团队操作最多并发执行 16 个阻塞任务，等待容量超过 10 秒即终止请求。这些限制不代表实测性能。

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

## 网关受管 SSH 密钥

管理员可以为手工授权的目标启用非交互式 OpenSSH 密钥。该网关账号的所有有效会话都能使用对应的远端身份。请使用专用、最小权限的远端账号，保护网关目录和备份。不要通过浏览器、MCP 或剪贴板上传私钥。以下假设已有账号 `alice` 和目标 `dev` 的手工授权，两者的标识必须全小写。云同步目标不能启用。

1. 在网关私有目录直接部署 `managed.alice.dev.key` 和 `managed.alice.dev.known`。前者为 OpenSSH 批处理模式可直接使用的专用密钥，不依赖代理或交互口令。Windows 仅授权服务身份读取，Unix 仅所有者可访问。两者均为最多 256 KiB 的普通文件，不能使用链接，不能放置配套的 `.key.pub` 或 `.key-cert.pub` 文件。
2. 第二个文件仅写入一行已经独立核验的 known_hosts 记录，22 端口用 `hostname`，其他端口用 `[hostname]:port`。请通过独立渠道向主机所有者核对密钥。网关检查格式，连接时由 OpenSSH 验证主机密钥。
3. 运行 `spacelibre-gateway managed-key "$dir" alice dev on` 后重新登录。OpenSSH 严格验证指定的主机密钥，只允许公钥认证。变更或删除文件不会退回交互认证。计划轮换时先停用绑定，等待现有会话断开，替换两个文件后再启用。
4. `spacelibre-gateway managed-key "$dir" alice dev off` 恢复交互认证。要取消整项授权及绑定，请用 `revoke`。配置变更会在下次核对时使原会话失效。命令均不删除文件。请在远端注销废弃密钥，并妥善保管或清理本地文件。审计记录包含 `managed-key` 和 `terminal.managed`，终端请求不代表已成功认证。

## 使用边界

- 网关和 HTTPS 代理可接触终端输入和远程口令，必须由可信管理员维护。SSH 连接从网关发起。使用独立远端账号及主机侧权限控制。授权列表只限制首个 SSH 目标，不限制远端 Shell 内的操作。
- 每个账号最多同时登录 4 个浏览器连接，每个连接最多 8 个终端，整个服务最多 64 个 WebSocket 连接。连续 30 分钟没有终端操作或有效交互请求，或连接满 8 小时会退出。终端输出、心跳、团队列表和保险库同步不会重置空闲计时。每条 WebSocket 消息或帧上限为 100000 字节。约每 3 秒重新检查授权。断线关闭终端，长任务请在远端使用终端复用器。
- 浏览器支持密码与键盘交互认证、终端查找、复制粘贴和 ANSI 导出。查找可区分大小写、全字匹配，Enter 和 Shift + Enter 切换结果。终端获取焦点后，Ctrl + Shift + M 标记当前行，Ctrl + Shift + ↑ / ↓ 定位 OSC 133 A 提示符或手动标记。浏览器或系统可能占用快捷键，也可在查找栏使用按钮。多行粘贴需要确认。导出的明文可能含有敏感信息。浏览器不开放网关本机 Shell、桌面保险库、私钥、代理转发、端口转发、串口或 SFTP。网关账号与操作系统账号相互独立。协作权限和加密保险库仅适用于同一网关的用户。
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
- 菜单 `11`、`spacelibre-gateway audit "$dir"` 或 `spacelibre-gateway audit "$dir" alice` 可查看全局或单一账号作为操作人的记录。管理员操作显示为 `@admin`。私有目录中的 `audit.jsonl` 记录 Unix 秒、操作人、操作和资源，涵盖登录、授权、打开终端请求、共享、API 和保险库读写。记录请求不代表远端认证成功。不会记录终端内容、访问令牌或密钥。存储管理员可改写文件，请独立备份并保护副本。
- 本机执行 `spacelibre-gateway audit-archive "$dir" 90` 将超过 90 个完整日的记录移入新的私有文件 `audit-<时间戳>-<后缀>.jsonl`。天数允许 1–36500，命令输出归档条数。所有写入程序须使用同一版本。审计导出和 Vanta 统计只读取当前日志快照，正在读取时需等待读取结束再重试归档。JSON 损坏、缺少时间或末行不完整时保留原文件。归档期间写入需等待，也要预留磁盘空间。生成归档后中断可能产生重复记录。请单独检查归档并按需异地留存，程序不会定时删除。
- 已部署 SAML 服务提供方的环境可采用受信反向代理。使用独立 HTTPS 域名，在网关私有目录中新建 `sso.json`，包含字符串 `proxy_secret`（至少 32 个字符，使用随机生成的独立秘密）和 `domains`（例如 `["example.org"]`，精确匹配）。用 `spacelibre-gateway sso-link "$dir" alice alice@example.org` 绑定已有账号。绑定后拒绝该账号的令牌登录。通过代理后在登录页填账号、留空令牌，若启用了 TOTP 则照常填写。用 `sso-unlink` 恢复令牌登录并轮换令牌。
- **代理负责验证身份**。由可信服务提供方验证 SAML 签名、接收方、时效、重放及已验证邮箱。代理必须删除用户传入的 `X-Spacelibre-Proxy`、`X-Spacelibre-Email`，并且只在通过验证后向 WebSocket 升级及 API 请求注入网关共享秘密和真实邮箱。禁止将秘密返回浏览器或写入日志。普通的转发配置不会启用此功能。此代理模式下由代理处理 SAML XML。启用下节的直接登录模式时，网关会自行处理 SAML 响应。身份提供方注销后，已有连接需要在网关撤权或断开。

## 网关直接登录 SAML 2.0

可直接把网关配置为服务提供方。浏览器使用 SP 发起的 HTTP-Redirect 和 HTTP-POST 响应。此模式与上面的代理身份映射互斥。先在测试站点部署，保留本机管理权限。

1. 配置独立的外部 HTTPS 来源。在网关私有目录放入 `saml.json`，例如 `{"issuer":"https://idp.example.org/metadata","domains":["example.org"]}`。将身份提供方的元数据保存为 `idp.xml`，只允许管理员修改。必须通过独立受信渠道核对实体标识、登录 URL 和签名证书。文件本身作为本地信任依据，网关不从网络自动信任元数据、不校验元数据文件自身的签名。证书轮换时重新核对并更新文件、重启网关。
2. 需要 SP 凭据时，在该目录配置配套的 PEM 文件 `sp.crt` 和 `sp.key`。禁止分发私钥。启动网关后在身份平台导入 `https://你的域名/saml/metadata` 的元数据。用该地址作为 SP 实体标识，回复地址为 `https://你的域名/saml/acs`。配置签名响应或断言，NameID 使用已验证、唯一的员工邮箱。响应表单上限 512 KiB。禁止记录响应正文或 Cookie。
3. 用 `spacelibre-gateway sso-link "$dir" alice alice@example.org` 绑定已建立的账号。打开网关登录页，点击 SAML SSO，完成 IdP 验证后在两分钟内输入本地账号和已启用的 TOTP，提交登录。跳转请求五分钟有效。票据只能尝试登录一次。手机跨站登录请用系统浏览器。
4. 登录使用 [saml-rs](https://docs.rs/saml-rs/0.10.0/saml_rs/) 的响应验证和重放缓存。请求、票据和重放记录保存在单个网关进程内。反向代理应保持同一进程。已有终端按本地授权、IdP 提供的会话期限和网关最长时限检查。退出终端不会注销身份提供方，未实现 IdP 主动推送的单点登出或 SCIM 自动开户。禁用离职账号时要同步在网关撤权。

## API Bridge 和 Ansible

在网关站点对 `/api/v1/hosts` 或 `/api/v1/inventory` 发送 JSON POST，字段为 `account`、`token`、可选的 `otp`。仅返回当前账号可访问的目标及其 SSH 用户名、端口。这两个接口的 SSO 仅支持受信代理，不能使用浏览器直连 SAML 的一次性票据。JSON 请求体上限为 4096 字节。避免将凭据写入 URL、脚本、日志。接口不执行远程命令。

管理员可运行 `spacelibre-gateway inventory "$dir" alice > inventory.json` 生成 Ansible 动态清单脚本的 JSON 输出。Ansible 通过控制节点自身的 SSH 凭据连接。不要将此 JSON 当成带密钥的配置文件分发给他人。

要让 Ansible 在控制节点直接调用网关程序，请配置 `SPACELIBRE_API_URL`（只含协议和主机的 HTTPS 来源，本机测试允许 `http://127.0.0.1:8787`）、`SPACELIBRE_ACCOUNT`、`SPACELIBRE_TOKEN` 及需要时的 `SPACELIBRE_OTP`。由秘密管理工具临时注入令牌，不要提交到版本库。该模式使用令牌认证，启用 TOTP 时一次验证码只允许一次请求，不适合无人值守任务。

```sh
spacelibre-gateway --list
spacelibre-gateway --host ssh_dev
ansible-inventory -i /usr/bin/spacelibre-gateway --list
```

## 移动客户端

手机端使用同一个自托管网关和 Rust WASM 客户端，终端提供触控方向键、Tab、Esc 和 Ctrl+C。先在电脑或服务器上部署网关并配置 HTTPS，确保手机能访问。**只连接信任的网关**，它可以看到终端输入和输出。手机应用本身不运行 SSH 进程。需要保持联网，锁屏、切换应用或系统回收进程可能导致断线。

- Android 10 及以上使用 GitHub Release 中的 `*-android-preview.apk`。需要更新的系统 WebView。每次构建使用临时预览证书签名，不保证可覆盖安装。请先将保险库密钥单独备份。遇到签名不一致时，确认备份后卸载旧预览再安装新版。
- iPhone、iPad 和 Android 均可从浏览器访问站点，添加到主屏幕。外部登录代理需要跳转到身份提供方时，使用浏览器。
- Apple Silicon Mac 上安装 Xcode 并启动 iOS 16 或更新版本的模拟器。解压 `*-ios-simulator-arm64.zip`，在解压目录执行 `xcrun simctl install booted Spacelibre.app` 和 `xcrun simctl launch booted cn.spacelibre.ssh.preview`。这个包只供模拟器使用，不能装到 iPhone 真机。尚未提供商店版或 TestFlight。

Android 和 iOS 客户端启动时输入完整地址，例如 `https://ssh.example.org`。使用 ASCII 域名或标准 IPv4，可指定 HTTPS 端口。部署在根路径，证书须受设备信任。不能在地址中携带账号、授权参数、路径或片段。进入后在顶部核对主机名，点击顶部的 × 断开当前网关并返回。断开之前请先保存改动。主页面限制在选择的网关，跨站跳转和文件下载受限。通过终端工具栏把日志归档到加密保险库，可在电脑上查看。

在仓库根目录执行 `npm ci` 和 `node tests/mobile.mjs` 可用 Chrome 检查多语言地址输入页。构建网关并生成移动入口后，可用 `node tests/mobile-https.mjs` 在回环地址验证 HTTPS、WSS 和保险库入口，此测试需 OpenSSL。Android 构建使用 JDK 17、Android SDK 35 和 Build Tools 35.0.0，运行 `bash mobile/android/build.sh`。iOS 模拟器版本在 Apple Silicon Mac 上使用 Xcode，运行 `bash mobile/ios/build.sh`。

## 可选外部服务

下列管理命令在网关电脑的本机终端执行。网页用户使用另行授权的 AI 助手及工单界面。在对应命令的环境中单独提供所需设置，勿在长期运行的 `serve` 进程内设置云端 API 密钥。下文的 `"$dir"` 是网关私有目录。先在测试环境核对目标，再对生产主机授权。示例中的账号、主机、域名和计划均需替换。

### 云主机

- DigitalOcean 使用只读 `DIGITALOCEAN_TOKEN`。运行 `spacelibre-gateway do-list "$dir"` 查看具有公网 IPv4 的 Droplet，再用 `spacelibre-gateway do-grant "$dir" alice do-12345 operator` 重新查询指定实例并授权。列表命令最多读取 100 页。不会自动添加整批主机或修改云端资源。接口见 [DigitalOcean Droplets](https://docs.digitalocean.com/reference/api/reference/droplets/)。
- AWS 使用由可信管理员生成的 [EC2 describe-instances](https://docs.aws.amazon.com/cli/latest/reference/ec2/describe-instances.html) JSON。运行 `spacelibre-gateway aws-list "$dir" ec2.json`，然后用 `spacelibre-gateway aws-grant "$dir" ec2.json alice i-0123456789abcdef0 operator` 授权单台运行中的实例。优先使用公网 IPv4，没有时选用私网 IPv4，需确保网关可达。文件大小上限为 16 MiB。
- 两者都只导入地址和标签，默认端口 22。重复标识会拒绝写入。云端地址变化后需核对新地址，撤销旧记录再重新授权。首次登录须独立核对 SSH 指纹。

### 多云同步

网关本机登录官方 [AWS CLI](https://docs.aws.amazon.com/cli/latest/reference/ec2/describe-instances.html)、[Azure CLI](https://learn.microsoft.com/en-us/cli/azure/vm) 或 [Google Cloud CLI](https://docs.cloud.google.com/sdk/gcloud/reference/compute/instances/list)，选择固定的账号、区域和项目。DigitalOcean 直接使用只读令牌。不要在同步过程中更改账号和区域。使用 `aws`、`azure`、`gcp` 或 `do` 作为提供方。

```sh
spacelibre-gateway cloud-list "$dir" aws
spacelibre-gateway cloud-plan "$dir" aws alice operator i-abcdef,i-123456
spacelibre-gateway cloud-sync "$dir" aws alice operator i-abcdef,i-123456
spacelibre-gateway cloud-watch "$dir" aws alice operator i-abcdef,i-123456
```

列表输出实例标识、名称和地址。计划预览不写入。同步时以指定账号、提供方和标识清单为准，更新地址并撤销该提供方不再入选或停机的托管主机，保留手动授权。传入 `-` 清空此提供方的托管主机。监视命令立即运行一次，此后每五分钟重查。退出进程即停止。查询失败保留上次成功的授权，需检查告警。成功的空清单会撤销对应托管授权。撤销指定实例前请同时调整监视命令，避免重新授权。授权变化会断开该账号的在线会话。地址变化后仍需核对主机指纹。

命令末尾可加受信的本地 JSON 快照，替代在线查询。格式依次为 `aws ec2 describe-instances --output json`、`az vm list --show-details --output json`、`gcloud compute instances list --format=json` 和含 droplets 数组的 API 响应。快照不会自行从云端更新。

### Vanta 与 AI

配置 `VANTA_ACCESS_TOKEN` 或配置 `VANTA_CLIENT_ID` 和 `VANTA_CLIENT_SECRET`，后者按命令申请 [OAuth 访问令牌](https://developer.vanta.com/docs/quickstart/manage-vanta)。读取请求使用 `vanta-api.all:read`。发布证据另外需要 `vanta-api.all:write` 和 `vanta-api.documents:upload`。命令均由本机管理员启动。

- `vanta-tests "$dir"`、`vanta-report "$dir"` 分页读取[待处理检查和失败资源](https://developer.vanta.com/docs/guides/query-test-results-and-filter-for-failing-resources)。各列表最多 100 页，超限会报错。
- `vanta-documents "$dir"` 列出文档。先用 `vanta-summary "$dir"` 在本机审阅最近 24 小时的事件计数。汇总不含账号、主机或命令。
- 按 [Vanta 证据流程](https://developer.vanta.com/docs/guides/upload-a-document)，用 `spacelibre-gateway vanta-upload "$dir" 文档ID --summary` 上传新生成的汇总草稿，也可将最后一个参数替换为审阅过的 PDF、JSON、CSV 或 PNG 文件路径，最大 16 MiB。请确认内容允许外传。用 `spacelibre-gateway vanta-submit "$dir" 文档ID` 单独提交该文档。操作会对实际租户生效，不会自动整改资源。

`spacelibre-gateway ai "$dir" MODEL < question.txt` 从标准输入读取最多 16 KiB，由本机 [Ollama](https://docs.ollama.com/api/generate) 的回环端口 11434 处理，仅打印回答。PowerShell 可用 `Get-Content -Raw question.txt | spacelibre-gateway ai $dir MODEL`。请选择已经安装的本地模型。不会自动读取终端、保险库或工单，也不会执行返回的命令。请先删除问题中的凭据与机密信息。

### 终端 AI 助手

在网关私有目录创建 `ai.json`，例如 `{"provider":"ollama","model":"你的本地模型","accounts":["alice"],"daily_limit":20}`。登录后在主机侧栏打开 AI，可以输入问题，或在当前终端先选取一段文本，点击「复制所选内容」将它放入草稿。核对并删除机密数据，确认模型后再点击发送。不会自动抓取屏幕、读取保险库或执行模型回答。回答按纯文本显示，可手动复制。关闭面板会清空本地草稿和结果，已发送的请求无法撤回。

- 本机模式使用 [Ollama](https://docs.ollama.com/api/generate) 的回环地址，默认端口 11434，可配置数字字段 `port`。请选择已安装且可信的本地模型。
- 云端模式设置 `provider` 为 `openai`，指定账号可使用的文本模型，在网关进程的密钥管理环境中配置 `OPENAI_API_KEY`。请求会把草稿传给 [OpenAI Responses API](https://developers.openai.com/api/docs/guides/text)，使用 `store=false`，可能产生费用。仍需核对服务提供商的数据保留和合规条款。未授权账号默认关闭。
- 每日限额 `daily_limit` 允许 1 至 10000 次。每个账号按 UTC 日期记录次数，扣除配额后模型请求失败仍计入。问题最多 16 KiB，回答最多 32 KiB，网关最多同时处理四个请求。审计记录账号和服务名，不记录问题和回答。更换模型或名单后用户需重新登录。请求在等待时不会阻塞终端数据收发。

### 订阅与企业工单

Stripe 是可选的管理员操作，默认账号不要求订阅。在测试模式使用测试密钥和测试价格 ID。设置 `STRIPE_SECRET_KEY`、`STRIPE_PRICE_ID` 及 `SPACELIBRE_RETURN_URL`（自己的 HTTPS 返回页面）。**正式环境中的结账会创建真实订阅并产生费用**。上线前核对价格、税务、退款、续费与取消流程。

1. 本地管理员运行 `spacelibre-gateway billing-require "$dir" alice`。该账号会暂停访问并分配新的订阅关联码。不要对管理员、无关账号执行。此前版本已绑定的订阅请先使用下述手动同步做一次迁移。
2. 通过 HTTPS 向 `/api/v1/stripe/webhook` 配置 [Stripe 快照事件](https://docs.stripe.com/billing/subscriptions/webhooks)，选择 `customer.subscription.created`、`updated`、`deleted`、`paused`、`resumed`。代理必须保留原始正文和 Stripe-Signature。仅在启动网关的进程配置独立的 `STRIPE_WEBHOOK_SECRET`、`STRIPE_WEBHOOK_MODE=test` 或 `live` 和同一 `STRIPE_PRICE_ID`。不要向监听进程提供支付 API 密钥。开启 HTTPS 外部来源并重启服务。网关核对 [Stripe 签名](https://docs.stripe.com/webhooks)、五分钟时间窗口、环境、账号、关联码、订阅及客户。事件乱序时忽略旧事件，同秒冲突优先停用。已取消订阅不能被后续事件恢复。
3. 从管理进程运行 `spacelibre-gateway checkout "$dir" alice` 创建 [Stripe 托管结账页面](https://docs.stripe.com/api/checkout/sessions/create)，只向本人提供链接。每次调用可能生成新会话，请勿重复下单。有效或试用状态且价格匹配时，回调会自动更新账号截止时间。暂停、欠费或取消时停止访问。已连接的会话在下次授权检查时断开。
4. `spacelibre-gateway billing-sync "$dir" alice sub_XXXXXXXX` 从 Stripe 拉取并核对已有订阅，首次可由管理员绑定。已绑定后可单独运行 `billing-watch "$dir" alice` 每小时核对，网络失败不延长授权，退出该进程停止轮询。收到同秒冲突、漏接事件或初次迁移时应主动核对。
5. 在 Stripe 配置 [客户门户](https://docs.stripe.com/api/customer_portal/sessions/create)，管理员运行 `billing-portal "$dir" alice` 获取短期链接，只向核实过的本人提供，用于管理支付方式、发票或取消订阅。允许的操作由 Stripe 后台配置决定。付款、退款、税务及客服仍由商户负责。
6. `billing-reset "$dir" alice` 重置本地关联并保持停用，用于更换订阅。 `billing-off "$dir" alice` 解除本地订阅限制。两者均不会取消 Stripe 扣款，需先通过 Stripe 处理原订阅。

### 企业支持工作台

网页侧栏「支持工单」支持选择 P1、P2、P3 优先级、追问、关闭和重开。网关管理员和授权客服能看到工单，普通账号只能查看自己的工单。正文是私有目录中的可读文本，请勿提交密码、密钥或支付信息。每账号最多 8 条未结工单，保留最近 100 条记录，优先淘汰最早已结工单。每条工单可保留 64 次追问及答复，合计上限 32 KiB。升级后旧工单最近一次答复会保留，早期版本未保存的历史无法恢复。

```sh
spacelibre-gateway support-agent "$dir" bob on
spacelibre-gateway support-queue "$dir" 0
spacelibre-gateway ticket-assign "$dir" alice 1 bob
spacelibre-gateway tickets "$dir" alice
spacelibre-gateway ticket-reply "$dir" alice 1 < reply.txt
spacelibre-gateway ticket-close "$dir" alice 1
spacelibre-gateway ticket-reopen "$dir" alice 1
spacelibre-gateway support-alerts "$dir"
```

客服角色是全网关权限，按最小权限分配。客服重新登录后打开「待处理队列」，可认领、答复、退回队列、关闭。管理员可用 `ticket-assign` 改派，将客服名替换为 `-` 可解除分派。撤销角色用 `support-agent "$dir" bob off`，并重新分派未结工单。队列每页 6 条，按待回复的截止时间排序。点击刷新查看新进展。

默认回复目标依优先级为 60、480、1440 分钟，按自然时间计算。可将网关私有目录的 `support.json` 写成 `[30,240,720]`，每项 1 至 43200 分钟，适用于新计时。收到答复后暂停计时，再次追问或重开后重新开始。连续追问不会延迟截止时间。目标只是内部运营设置，项目不提供外部坐席或合同 SLA。

默认不向外部推送。先用 `support-alerts` 本地预览逾期工单。确需接入内部值班系统时，单独为通知进程配置 `SPACELIBRE_SUPPORT_URL` 和至少 24 字符的 `SPACELIBRE_SUPPORT_TOKEN`。管理员运行 `support-notify "$dir"` 发送一轮 HTTPS POST 或 `support-watch "$dir"` 每分钟检查。请求使用 Bearer 认证，包含事件、工单账号和编号、优先级、负责人、截止时间，不含正文。成功后标记已通知，失败后轮询进程会重试。只运行一个通知进程，接收方按 owner、id、due 去重。停止进程即可停止自动通知。

## 开发和测试

在仓库根目录使用 Node.js 24、Rust 稳定版及与锁文件匹配的 wasm-bindgen CLI。

```sh
npm ci
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.129 --locked
npm run gateway
npm run test:web
```

构建将 `web/dist` 嵌入 `web/target/release/spacelibre-gateway`（Windows 带 .exe）。仅部署静态文件无法建立 SSH。自动验证需要 Chrome、Python 和 Paramiko。网关测试还会核对实际二进制的帮助和版本输出与仓库文档。SSH 测试使用临时目录和回环 SSH 服务。
