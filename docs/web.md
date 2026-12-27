# Web gateway and mobile clients

**English** · [简体中文](web.zh-CN.md) · [Wiki](https://github.com/spacelibres/spacelibre-termius/wiki) · [Downloads](https://github.com/spacelibres/spacelibre-termius/releases/latest)

The Rust WebAssembly client manages sessions and messages in your browser. A native gateway serves the site, runs WebSockets and connects to targets using system OpenSSH. Place it on a machine that can reach your hosts. Modern browsers need WebAssembly and WebSocket support. The desktop app also works independently.

Run `spacelibre-gateway --help` for syntax or `spacelibre-gateway --version` for the active version. See the [command and API reference](reference.md) and [update guide](updates.md). One-shot commands and the management menu do not start automatic downloads.

Desktop setup never starts the web gateway. The desktop's two-second delay before its first background update check does not apply to `serve`. The managed gateway retains its webhook and idle-session policy. Verify the two gateway paths with the release tests in the [update guide](updates.md).

The [Linux deployment](updates.md) uses `spacelibre-gateway release-hook` for signed release notifications and `spacelibre-gateway serve-managed DIR [port] [https://external-origin]` for the supervised web and MCP gateway. Use the release build with systemd. Only the separate notification process serves `POST /hooks/github` on loopback port 18788. Regular `serve` keeps its existing manual restart behavior.

## Device sync

### Personal sync and password recovery

1. On a trusted desktop, choose **Device sync → Personal sync**. Confirm the scope before uploading. An unlinked PC creates a personal space automatically. Existing personal PCs keep their space. Opening the panel alone on a new installation does not register or upload anything. An existing team pairing stays separate.
2. Use **Copy login** and save the full `sl1:username.password` string in a password manager. The desktop generates both random components. The masked field closes after one minute or when leaving the panel. Copying is manual. Clear the clipboard after use. **Sync login** shows it again while this device is linked. Anyone holding it can recover saved passwords. Never send it to a website, administrator or support agent.
3. On an unlinked desktop, paste it into **Sync login** and click **Restore on this device**. One sign-in adds the missing SSH profiles and locally protects the recovered passwords. Existing profiles with the same address, username and port are preserved. No hosts from the new computer are uploaded until you opt in there. Use **Restore on this device** again to import later additions. Keep the previous space's login before stopping an existing link.
4. **Quick sign-in** opens the browser with a separate, short-lived password. Public personal endpoints from the encrypted sync appear in Web SSH without an administrator. A prior pending request for an eligible host is retired. Existing operator decisions, private networks, unresolved names and team accounts remain subject to review. Web SSH checks host keys and prompts for remote authentication. It does not receive the desktop decryption key. The gateway still handles what you type in the web terminal.

**What is stored.** The gateway sees names, addresses, usernames, ports, request history, IP and OS. Rust opens eligible OS-protected passwords only for their exact endpoint and seals them on the desktop with AES-256-GCM, a fresh 96-bit nonce and authenticated host fields. Separate HMAC-SHA-256 derivations from the random 256-bit password provide the encryption key and sign-in proof. The service stores a hash of the proof and encrypted records. The desktop protects its login and device ticket in `device.bin`. Private keys, host trust, proxies, tunnels, commands, SSH configuration and interactive passwords you did not save are excluded. Restored profiles are ordinary direct SSH entries. Review aliases and fingerprint changes on each computer.

**Changes and deletion.** An unlocked publishing desktop checks every 15 seconds. Changes merge by address, exact user and port, up to 100 endpoints and 300 recent requests. The last uploaded change to an endpoint wins. A local deletion leaves the remote copy intact. Removing a saved password and synchronizing updates that record. **Host details and history only** switches to metadata uploads without erasing prior backups. **Delete · Encrypted backup** removes the server's encrypted records, invalidates the personal login and withdraws self-service grants. It keeps metadata and separate operator grants. **Clear synced data** on the website deletes the entire personal space. **Stop sync** disconnects this device and the space's quick browser sessions. A backup can remain recoverable for up to 180 days of inactivity. A website recovery code cannot decrypt it. Losing the login and every linked desktop loses password recovery.

**Gateway and tests.** The existing desktop JSON endpoint accepts `personal` with proof, explicit enrollment and changed encrypted records, `personal_login` with username, proof and OS, and `personal_remove` with proof. Writes require a valid personal device ticket. Each encoded record is at most 4096 bytes. Public hostnames must resolve exclusively to eligible addresses. The gateway rechecks on every start, supplies the checked numeric address to OpenSSH and keeps a host key alias for the original endpoint. Special-use, local and mixed answers fail closed. Per minute the gateway allows up to 24 personal starts per space, 32 per destination IP and 2048 overall. Keep outbound network policy in place. Rust tests cover tampering, scoped login, restoration, filtering and deletion. Browser tests exercise approval state changes without opening a public SSH session.

### Browser sign-in and metadata sync

1. On a trusted desktop, select **Device sync → Quick sign-in**. The default browser submits a hidden 16-character password automatically and opens [the workspace](https://termius.spacelibre.cn/quick). No copying, typing or second click is needed. This signs the browser into the desktop’s sync space. If the launch is blocked, expand **One-time password** and enter the unused password on that page within five minutes. Reopening an existing metadata-only link opens that page directly. For an expired or different browser, choose **Quick sign-in** again to generate a new password. Only the newest unused password for a space is valid.
2. Select **Sync all SSH hosts automatically** to include existing, new and edited saved SSH profiles and their request history. This persists your choice. To limit uploads, check individual profiles and press **Sync selected**, even with an empty selection. The gateway can read the records. Private keys, passwords, shell commands and terminal contents are excluded. The unlocked desktop checks every 15 seconds and the open web list every 10 seconds. Up to 100 endpoints and the latest 300 requests are retained. Changes merge by address, user and port. Request IDs prevent duplicates. Deleting a host locally does not delete its server record.
3. In a personal **PC** space choose **Recovery code** on the website. Store the 87-character code privately while it is displayed for one minute. Anyone with it can access, modify or erase the synced records. Generating a replacement invalidates the old code but does not end active sessions. Paste the whole code into Quick sign-in on another browser, or expand **Recovery code** on an unlinked or empty new desktop and choose **Import hosts**. Review the recovered list, then use **Add host** to put a profile in the local vault. This does not share the new computer's own profiles. There is no recovery from an IP or OS. The old 0.0.48 in-memory personal space cannot be recovered after a restart. Share the local originals again once.
4. **Sign out** ends that browser login. On a shared computer sign out of both Web SSH and Quick sign-in if both are in use. **Stop sync** removes that PC and revokes all quick browser logins in the space. Save a recovery code first. When no desktop, recovery code or encrypted backup remains the personal space is deleted. **Clear synced data** in a personal space deletes that space and invalidates all its codes and devices. Local vaults are unaffected.

When you click Quick sign-in, Rust binds `127.0.0.1` on an OS-selected port. The authenticated desktop request registers the password digest and optional `port`. The default browser opens a random local path valid for one navigation within 60 seconds. The page replaces that path in history and sends the password only in a form body to `https://termius.spacelibre.cn/api/v1/quick/launch`. The gateway checks the exact loopback Origin and issued port, consumes the same one-use password as manual entry, sets the HttpOnly sync cookie and redirects to `/quick`. A failed exchange sets no cookie. No password goes into a URL or the clipboard. Do not share the temporary address. Keep JavaScript and cookies enabled. Older desktops without a port still support manual login. Mobile and standalone browsers can resume an existing session or use manual sign-in. Recovery codes and personal sync logins are excluded from automatic submission.

After Quick sign-in the host workspace occupies the full window. Use **Hosts** to expand a host's requests, or **Connection history** for the latest requests across all hosts. The search field filters both views by name, address or user. The host list scrolls under fixed column headers on desktop and switches to stacked entries on small screens. The sign-in illustration is hidden. Layout tests use 13 hosts, 31 requests, light and dark themes and mobile RTL.

### Browser SSH and sessions

After [Quick sign-in](https://termius.spacelibre.cn/quick), choose **Web SSH** to open the workspace, or select it on a host row to connect directly. No second website account or token prompt appears. Reloading `/quick#ssh` restores the workspace while the ticket is valid. Check the fingerprint before entering the remote SSH credentials. A lock indicates missing host permission. Use **Device sync** to return or **Account** to deliberately open the separate account flow. Signing out of a quick terminal revokes that browser's quick ticket.

The Rust gateway validates the browser cookie on the same-origin `/session` WebSocket with the first message `{"quick":true,"live":true}`. A separate valid account login is reused for the same paired account, or for a personal space with no matching PC grants and at least one bookmark already granted to the signed-in account. This opens the normal account workspace with its own logout and history. Otherwise the connection is terminal-only. Ordinary paired members can use their assigned targets. Administrator, support, TOTP, SSO and managed-key accounts need their normal authentication for those grants. Quick access alone provides no team, portal, assistant, vault or support operations. The gateway checks the quick ticket, pairing and effective grants before each start and every three seconds. The `grants` message updates terminal-only clients without opening a new socket. The older `{"quick":true}` handshake still works with a fixed list and disconnects on loss of a grant. Expired or invalid sessions close the entire socket. Terminal requests appear in the corresponding space or account history.

#### Request and approve a host in the browser

1. Select **Request access** beside a saved host in **Device sync** or a locked host in the Web SSH sidebar. Verify the SSH user, address and port. You can cancel a pending request or work in another terminal while you wait.
2. An administrator opens [Admin portal](https://termius.spacelibre.cn/?account) → **Host access** to review requests. The visible list checks every five seconds and on focus. **Refresh** checks immediately. Verify the requester separately, match the PC ID or paired account and inspect the exact destination before choosing **Allow** or **Decline**. IP and OS are context only. Never grant a target based solely on its label. The list includes approved web grants with **Revoke**.
3. Stay in Web SSH. When approved, select the host to connect. Approval alone never starts SSH. Device sync checks every ten seconds and on focus and also offers **Connect**. When declined or revoked, request again only after resolving the reason. To remove your own web grant, select **Revoke**. Check the host fingerprint and authenticate directly to the SSH host.
4. If you administer the service, open **Admin portal** from the bottom of Device sync in the same browser. After administrator authentication, switch back to Web SSH or Device sync and choose **Approve and connect**. Web SSH waits up to 12 seconds for the exact grant before opening the terminal. If it times out, select the host once it appears. Confirm the exact destination. The server checks the administrator session again for each direct approval. A quick password or recovery code alone cannot approve anything.

Personal spaces and ordinary paired members can request their own synced endpoints. A web grant is limited to that sync space. Existing account grants, managed keys, SSO, TOTP and privileged account rules remain separate. Web SSH applies changes on the next check, normally within three seconds. Removing or changing an authorized target ends its terminals and leaves unrelated shells running. Automatic checks do not extend the 30-minute idle or eight-hour session limits. Web approval is independent of manual or account grants to the same destination.

When there are locked hosts available to request, Web SSH checks the administrator session on focus and every 15 seconds while visible using `host_role` at `/api/v1/quick`. The response contains an `operator` flag and a `binding` for this quick ticket. The browser sends the binding in `X-Sync-View` with subsequent quick actions. A mismatched header returns HTTP 409 so a stale tab cannot approve a host in a different session. The binding alone cannot sign anyone in.

The same-origin `/api/v1/quick` JSON actions are `host_request` and administrator-only `host_allow` with the exact saved `host`, and `host_cancel` with the review `id`. The server accepts no client-selected role or target ID on submission. The administrator portal uses `host_inbox` (offset, 16 per page), `host_approve`, `host_decline` and `host_revoke` (review ID in `resource`). The gateway stores reviews inside each private workspace. `host-inbox.json` indexes up to 8,192 entries. Each space holds up to 100 reviews, including at most 16 pending. Pending, declined and revoked entries expire after seven days. Approved grants remain until withdrawn, revoked or the space is removed or expires. Protect recovery codes and gateway backups. Browser and Rust tests cover cancellation, rejection, duplicate and stale requests, denied self-approval, two-browser approval, direct approval, loopback SSH and live revocation.

#### Optional manual PC grants

For operators maintaining pre-existing personal PC grants, the 32-digit hexadecimal PC ID from Web SSH identifies a space and cannot log anyone in. After independently checking ownership and the target, atomically place a private `quick-grants-<PC ID>.json` file in the gateway data directory. Example for a single destination

```json
[{"id":"dev","name":"Dev","user":"alice","address":"dev.example.org","port":22}]
```

Use up to 100 validated targets with unique IDs. Only synced entries matching an approved address (case-insensitive), exact username and port are usable. Remove the entry or file to revoke access. Live clients pick up valid changes on the next check. Clearing and recreating a space generates a new ID. Remove obsolete files separately. A recovery code can restore access to the space and its approved destinations, so protect it like a credential. Manual file grants do not transfer SSH passwords, keys or trust records. Tests in `desktop::quick`, `tests/portal.mjs` and `tests/web.mjs` cover both entry points, reload, logout, privilege separation, address matching, revocation, mobile RTL layout and a real loopback shell.

The site keeps separate, host-only HttpOnly, SameSite=Strict cookies for sync and account login. HTTPS uses Secure and the `__Host-` prefix. Plain HTTP is only for loopback development. Browser logins last up to 30 days. Administrator, support, TOTP and managed-key gateway accounts have an eight-hour limit. SSO continues to follow its identity provider. Expiration, logout, account disablement, membership changes and token rotation are checked server-side. A page reload can resume a login, not a running terminal. Active SSH connections retain their own idle and lifetime limits below.

The Rust routes require exact same-origin JSON POSTs of at most 4096 bytes. `/api/v1/session` handles login with account, token and otp, resume and logout. `/api/v1/quick` accepts login with password, resume, records, recovery, clear and logout. Only the server handles the cookie secrets. Desktop `quick` sends the password digest and OS family. The server observes the source IP. `restore` accepts the recovery code and OS with a fresh desktop credential. The gateway stores hashed credentials and private JSON under its data directory. Protect it and its backups. Up to eight browser logins per scope and eight personal desktop keys are kept, replacing the oldest. Desktop keys expire in 180 days for personal spaces. Personal data is unavailable after 180 days without a write and pruned when allocating a space. Maximum 4096 spaces, 512 pending quick passwords and 256 new spaces per hour per process, including at most 16 per IP. Tests cover restart persistence, recovery, credential isolation, logout, account changes, grant denial and authorized loopback SSH in `desktop::quick`, `remember`, `link::`, `tests/portal.mjs` and `tests/web.mjs`.

### Optional account pairing

To bind a persistent account, save your recovery code and stop personal sync, then select **Pair desktop → Generate password** and approve from a signed-in portal. Desktop pairing targets **https://termius.spacelibre.cn** only. Windows Hello unlocks the app locally. Mobile browsers can use either flow. Mobile launchers do not generate passwords.

- The desktop starts a challenge with a random private proof. The gateway receives only the OS family as device data and observes the source IP. The web confirmation shows both. The IP may belong to a VPN, proxy or NAT. OS is self-reported. Neither field grants access. Only approve your own desktop. The 16-character password expires in five minutes. A restart of the gateway drops pending challenges. The original desktop polls every three seconds and alone can redeem approval once.
- A successful pairing replaces the previous desktop link for that account for up to 30 days. The desktop restores the protected session and approved selection from `device.bin` next to the local vault on startup after unlocking. The open, unlocked app refreshes every 15 seconds. The website refreshes the open dialog every 10 seconds without extending idle login time. After a failure retry or generate a fresh password. Re-pair after expiry, credential rotation, or a change to grants. Browser logout alone leaves the desktop linked.
- Pairing reads existing website grants and personal records. Automatic or selected sync shares only approved saved SSH names, host strings, effective profile users and ports, request IDs and times. The gateway can read these records. They are separate from the end-to-end encrypted text vault. No keys, SSH secrets, trust decisions, terminal content, proxy, jump, configuration files or commands are copied. Local aliases and private networks may resolve differently. Review the destination and verify SSH fingerprints separately on each side.
- The shared view combines a case-insensitive address with an exact username and port. The web grant label wins, followed by the latest uploaded name. Existing profiles and their local credentials remain unchanged. **Add host** on the desktop saves a new ordinary SSH profile. On the web, only administrators can turn a personal entry into a gateway target by reviewing the prefilled form, assigning a unique ID and confirming. This changes the account and requires signing in and pairing again. Members cannot create grants through sync.
- Keep up to 100 personal endpoints and the latest 300 SSH requests per account. Requests do not attest successful login. Desktop history follows saved profile IDs, including older requests if a profile was edited. Web SSH requests are collected independently of pairing. Unsaved quick connections are excluded. Editing an endpoint requires a new selection in selected-only mode. Deselect and apply to stop sharing future requests. Deletion does not propagate. **Stop sync** cancels pairing and leaves records. **Clear synced data** also removes the shared copies. It leaves local data, grants and audit entries intact. If a desktop cannot reach the server, revoke on the website.
- The Rust endpoint `POST /api/v1/desktop` accepts desktop JSON up to 512 KiB, a bearer proof for begin/poll/cancel or a scoped bearer for sync/stop, and no Origin header. Browser actions use the authenticated WebSocket. At most 512 pending requests, 16 per IP. Keep the loopback backend private and let [Caddy](https://caddyserver.com/docs/caddyfile/directives/reverse_proxy#defaults) set one X-Forwarded-For address for the hosted origin. Direct local tests use the socket address. Device tickets and quick spaces keep the handshake IP and OS. Personal records live in a separate private file. Protect the data directory and backups.
- Run the gateway `desktop::tests`, desktop `link::` tests, `npm test` and `node tests/portal.mjs` after building both apps. They cover spoofed IP rejection, replay, consent, merging, credential changes, isolation and clearing on disposable accounts. Test production pairing only on an account approved for that purpose.

## Downloads and terminal clipboard

Open [Download](https://termius.spacelibre.cn/downloads) without an account. Each link supplies the complete filename, including version, platform and extension. The portal header and sign-in links follow the active foreground color in dark mode. The hosted site serves six platform files and their sizes and SHA-256 values. Android is a preview and the iOS archive is for the ARM64 simulator. The WASM client accepts fixed file names and a canonical version. The [mirror service](updates.md) supplies the catalog separately. The local portal links to the hosted downloads page.

In a terminal, right-click a selection to copy. Once copying succeeds the selection clears. Right-click again to paste plain text. Multiline input still requires approval. Shift + right-click, touch and applications using mouse tracking keep their default handling. Grant clipboard access only on a trusted site. Without clipboard support use the native menu. Read-only guests may copy. Input requires a controlling grant. Review broadcast targets before pasting.

## Hosted access and registration

Open [the web portal](https://termius.spacelibre.cn). Mobile launchers prefill that address. You can change it before connecting. The link opens no local vault. Register with a lowercase account ID and an operator's 15-minute invitation. Save your access token privately before leaving the result screen. The invitation only works once, for the exact name and original issuer permissions. Sign in with your account, token and optional TOTP. A new user has no hosts or teams.

The first operator is provisioned from the private gateway directory with `spacelibre-gateway add-user DIR operator` then `spacelibre-gateway portal-admin DIR operator on`. Protect the one-time output. Only the server CLI can grant or remove this role. Use User management or the CLI to define trusted target grants and writable teams for that operator. Turn off with `portal-admin DIR operator off`. On the hosted server run account commands as the service identity with the correct home and data paths.

**First host and team**. In User management choose New host. Enter a unique ID, label, verified hostname or IP, port and SSH user. New group creates a team in which the operator has write access. New IDs use lowercase letters, digits, underscores or hyphens. Existing teams and names with stored team vaults cannot be claimed. These changes affect the operator's own grants, invalidate current sessions and MCP tokens, and require a fresh sign-in. Finish active work first. Adding a target does not connect or import a private key. Confirm the SSH fingerprint independently on first use.

Select a member and submit the host and team lookup to see assigned host IDs and team roles. Revoke any delegated copies before deleting a catalog host. Remove managed bindings first and use cloud management for synchronized targets. CLI provisioning remains available. Only entrust portal administration to operators allowed to reach network destinations from the gateway.

**User management** lists 25 accounts at a time. Invite or cancel an invitation by name. Reissuing replaces the previous invitation. Select a non-admin account and confirm a host grant, revocation by ID, team read/write change, membership removal or account disable. Operators can delegate their own granted host definitions and writable team memberships. Private keys and managed bindings are excluded. Changes end affected sessions on recheck. Rotation via the CLI restores a disabled account. Member actions cannot modify an operator account. Granting SSH permits remote shell activity. Limit rights on the target separately.

Registration uses same-origin `POST /api/v1/register`. The portal and MCP controls use the authenticated WebSocket. Check deployed version with `GET /api/v1/version`. See [deployment](updates.md) and [the skill directory](https://github.com/spacelibres/spacelibre-termius/tree/main/skills).

## Hosted MCP access

1. Sign in, open MCP and issue a separate Bearer token. It expires in one hour. Issuing a replacement invalidates the old token. Use Revoke to remove it. The server checks enabled status and account fingerprint on each request.
2. In a trusted client configure [Streamable HTTP](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/streamable-http) at `https://termius.spacelibre.cn/mcp` with that token from private storage. Never send your account token, invitation or SSH password to a tool. This is a stateless POST/JSON endpoint with a 4 KiB request limit. It offers no SSE, OAuth login or remote shell. It rejects foreign browser origins. Legacy initialization and 2026-07-28 per-request metadata are supported. For modern requests match the protocol version, method and tool name headers to the request.
3. Call `app_info`, `ssh_engine` or `host_inventory` with an empty object. Results describe the gateway and the issuing account's authorized targets. Confirm a revoked token returns 401. Audit entries exclude token values and tool responses.

## Local MCP over stdio

Use the installed native gateway from a private terminal. The browser, mobile shells and WASM do not launch child processes. These commands never start a network listener. The server provides tools only. It supports [MCP stdio](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/stdio) with per-request metadata for 2026-07-28 and initialization for 2025-11-25, 2025-06-18 and 2025-03-26.

For a desktop MCP host that accepts a JSON server configuration, replace the example path with the absolute path to your gateway.

```json
{"mcpServers":{"spacelibre":{"command":"/usr/bin/spacelibre-gateway","args":["mcp-server"]}}}
```

- `spacelibre-gateway mcp-server` exposes `app_info` and `ssh_engine`. Both take an empty object. The latter runs fixed local queries, also available through `spacelibre-gateway --ssh-info`. Neither connects to hosts, runs remote commands, opens files on a host or reads the desktop vault.
- Only an administrator who intends to disclose host grants should use `spacelibre-gateway mcp-server DIR account`. This adds `host_inventory` for one fixed local account. It rechecks the account at each call and returns host IDs, labels, addresses, ports and usernames. It grants the attached MCP host access to that metadata without interactive login. Keep tokens, passwords and key material out of configuration. Never share the gateway directory.
- `mcp-list` and `mcp-call` start a local program chosen by the operator. Supply a trusted absolute executable path, an EXE on Windows, followed by its arguments. Inspect the tools before each explicit call. The child runs with your OS permissions, even though the client passes only selected system environment variables. Tool results are untrusted. The client never executes returned instructions. The native client uses stdio only. Hosted HTTP is a separate server interface. There is no remote shell tool.

Try both roles locally on Windows PowerShell.

```powershell
$g = (Get-Command spacelibre-gateway.exe).Source
& $g mcp-list $g mcp-server
'{}' | & $g mcp-call ssh_engine $g mcp-server
```

On Linux or macOS, set the path to the installed binary.

```sh
g=/usr/bin/spacelibre-gateway
"$g" mcp-list "$g" mcp-server
printf '%s\n' '{}' | "$g" mcp-call app_info "$g" mcp-server
```

Pass one JSON object on stdin for a call. Stdout carries JSON only. The client allows 30 seconds, 64 list pages and 8 MiB of incoming data, with 1 MiB per line. Tool errors exit nonzero. For credentials, use a trusted server's own protected local store.

## Shared session delivery

The room list includes a per-connection `joined` flag. A dropped listener loses control and leaves the stale view at the next successful room poll, normally every 2.5 seconds. A failed poll also closes the guest view. Rejoin to see new output. There is no automatic replay. Gateway WebSocket authentication, recurring access checks, audit and team operations run through at most 16 concurrent blocking workers. A 10-second wait for capacity ends the request. These bounds are not performance guarantees.

## Local quick start

1. Install OpenSSH Client on the gateway machine. On Windows, open **spacelibre SSH Web** in Start or run `spacelibre-gateway.exe` from the portable folder. On Ubuntu run `spacelibre-gateway`. On macOS run `"/Applications/spacelibre SSH.app/Contents/Helpers/spacelibre-gateway"`.
2. Choose `1` to create an account. Use up to 64 lowercase letters, digits, underscores or hyphens. Save the access token immediately. It appears once. Give each person their own account.
3. Choose `2` and enter the account, host ID, display name, address, SSH port and remote username. Each account needs unique host IDs such as `dev`. Press Enter for port 22. Check grants with `7`.
4. Choose `3` and keep the window open. Visit the [local login page](http://127.0.0.1:8787) with your gateway account and token. Verify the SHA256 fingerprint separately with the server administrator before entering `yes` and the remote password. Stop and investigate unexpected changes.
5. Sign out to close your terminals. In a separate management window, choose `4` to revoke a host, `5` to rotate the token or `6` to disable an account. Rotation reactivates a disabled account. Changes to grants end that account's current connections. Press Ctrl+C to stop the server.

The installer leaves the gateway stopped. Protect its private directory so only administrators can access token digests, plaintext target lists and per-user known hosts. Windows defaults to `%LOCALAPPDATA%\spacelibre\gateway`. Linux and macOS use `~/.local/share/spacelibre/gateway`. Uninstalling preserves data. Use a private terminal and clear the scrollback after viewing tokens.

## Remote access for multiple users

Run under a dedicated low-privilege account. Replace the Linux examples with real domains, hostnames and users. Send individual tokens over a separate protected channel. Keep them out of URLs and scripts.

```sh
dir="$HOME/.local/share/spacelibre/gateway"
spacelibre-gateway add-user "$dir" alice
spacelibre-gateway grant "$dir" alice dev "Development" dev.example.org 22 maintainer
spacelibre-gateway add-user "$dir" bob
spacelibre-gateway grant "$dir" bob test "Testing" test.example.org 22 qa
spacelibre-gateway serve "$dir" 8787 https://ssh.example.org
```

The gateway binds only to `127.0.0.1`. On the same machine, proxy a dedicated HTTPS site with a valid certificate. Preserve the browser Origin and allow the WebSocket upgrade on `/session`. Match the external scheme, hostname and non-default port exactly, without a path or trailing slash. A minimal Caddy configuration follows.

```caddyfile
ssh.example.org {
    reverse_proxy 127.0.0.1:8787
}
```

Use a second terminal to revoke grants, rotate lost tokens or disable accounts. Administrators should independently confirm key changes before maintaining known hosts.

```sh
dir="$HOME/.local/share/spacelibre/gateway"
spacelibre-gateway revoke "$dir" alice dev
spacelibre-gateway rotate "$dir" bob
spacelibre-gateway disable "$dir" alice
```

## Managed SSH identities

An administrator can enable a noninteractive OpenSSH key for a manual target grant. This authorizes every valid session for that gateway account to use the remote account. Use a dedicated, least-privileged remote identity and protect the gateway directory and backups. Never upload a private key through a browser, MCP or the clipboard. Start with an existing manual grant, for example `alice` and `dev`. Both IDs must be lowercase. Cloud-synced targets are excluded.

1. Provision `managed.alice.dev.key` and `managed.alice.dev.known` directly in the private gateway directory. The first is a dedicated key usable by OpenSSH in batch mode without an agent or password prompt. Restrict its Windows ACL to the service identity or use owner-only permissions on Unix. Both must be regular files up to 256 KiB, without links or adjacent `.key.pub` or `.key-cert.pub` files.
2. The second file must contain one independently verified known_hosts line for the exact destination. Use `hostname` at port 22 or `[hostname]:port` otherwise. Check the host key with the owner over a separate channel. The gateway checks the file shape and OpenSSH verifies the key on connection.
3. Run `spacelibre-gateway managed-key "$dir" alice dev on`. Sign in again. OpenSSH requires this host pin and uses public-key authentication only. Changing or deleting the files cannot enable interactive fallback. For planned rotation disable the binding, wait for existing sessions to disconnect, then replace both files and re-enable it.
4. Use `spacelibre-gateway managed-key "$dir" alice dev off` to return to interactive SSH. Use `revoke` instead to remove the entire grant and its binding. Changes invalidate active sessions at the next check. Neither command deletes files. Remove unused keys from the remote account and secure or retire the local files. Audit records include `managed-key` and `terminal.managed`. A terminal request does not prove successful authentication.

## Access limits and trust

- The gateway and HTTPS proxy can see terminal input and remote passwords. Use trusted administrators. SSH originates at the gateway. Grants limit the initial destination only. Use separate remote accounts and server-side controls to restrict shell activity.
- Each account allows four browser connections with eight terminals each. The service allows 64 WebSockets in total. Sessions expire after 30 minutes without terminal input or qualifying interaction, or after eight hours. Output, heartbeat, team lists and vault refreshes do not reset the idle timer. Messages and frames are limited to 100,000 bytes. Authorization is rechecked about every three seconds. A disconnect closes terminals. Use a remote terminal multiplexer for long jobs.
- Browsers support password and keyboard-interactive login, clipboard actions, case-sensitive and whole-word search, and ANSI export. Enter and Shift + Enter navigate results. Ctrl + Shift + M adds a mark. Ctrl + Shift + ↑ or ↓ navigates manual marks and OSC 133 A prompts. Use the search toolbar if the OS reserves a shortcut. Multiline paste needs confirmation. Plaintext exports may contain secrets.
- Browser users cannot access the gateway's local shell, desktop vault, private keys, agent forwarding, tunnels, serial ports or SFTP. Gateway accounts are independent of OS accounts. Sharing and vaults are scoped to one gateway.
- Desktop and web support 22 languages and 23 locales. The administrator menu is bilingual. System SSH prompts use the gateway language. Check HTTPS, origin validation, network restrictions, log redaction and revocation before deployment.

## Teams and shared terminals

Use menu `8` to change membership and `7` to list it. Sign in again after changes.

```sh
spacelibre-gateway team "$dir" alice ops write
spacelibre-gateway team "$dir" bob ops read
spacelibre-gateway team "$dir" charlie ops write
spacelibre-gateway team "$dir" charlie ops remove
```

A writer can sign into SSH, open **Collaboration** and select a team. Sharing starts view-only. Enabling shared input allows other writers to type **as the owner's SSH identity**. Each participant also needs an individual grant for the same address, port and remote username. Host IDs may differ. Readers can watch and cannot initiate sharing or type. Participants see new output only. The owner controls dimensions, which can affect full-screen programs on other screens.

End sharing before entering passwords, viewing sensitive files or handing off an identity. Closing the original tab, losing the owner connection or revoking the owner's grant ends sharing. Rooms exist only in one running gateway process.

## Personal and team vaults

1. Open the shield after login and select a personal or team vault. Administrators set read or write access via the menu. Host and vault permissions are separate. Team membership grants access to all entries in the team vault.
2. Save the browser-generated 32-byte random key in a password manager before the first write. Confirm that you saved it, enter a title and text, then save. To share a log, use **Archive to vault**, select the team, unlock, review and redact before saving. Recording is manual. Plaintext JSON is limited to 60 KiB per vault.
3. On another device, use the same gateway and vault and supply the key. Distribute team keys separately. The gateway receives no key and cannot recover it. Closing the panel requires another unlock.
4. The browser refreshes every five seconds when idle. A stale version is rejected. Keep your edits elsewhere, refresh, unlock, merge and save. Closing, switching vaults or signing out discards unsaved edits.

Web Crypto uses AES-256-GCM with the vault ID and version bound to each write and a fresh 12-byte random IV. Administrators see membership, access times, size and version. Users must trust their devices and the service delivering client code. This design does not protect against rollback, malicious frontend changes or copies already downloaded. Removing a member cannot revoke a copied key. For rotation, create a new team with the remaining users and save selected data in a new vault. Local desktop vaults and SSH credentials stay on the desktop.

## TOTP, proxy sign-in and audit

- In a protected local terminal use `9` or `spacelibre-gateway totp-enable "$dir" alice`. Import the private otpauth URI into an authenticator. Login uses six digits, the current 30-second interval and at most five attempts per interval. A successful code cannot be reused. Synchronize clocks. If a device is lost, the administrator can disable via `10` and enroll again. Protect the account file containing the recoverable seed.
- Use `11`, `spacelibre-gateway audit "$dir"` or `spacelibre-gateway audit "$dir" alice` for global or actor-specific history. Administrative actions use `@admin`. The private `audit.jsonl` contains Unix seconds, actor, operation and resource for sign-in, grants, terminal requests, sharing, API and vault access. A request does not prove successful remote authentication. Terminal text, tokens and keys are excluded. Storage administrators can change the file. Keep independent protected backups.
- Run `spacelibre-gateway audit-archive "$dir" 90` locally to move entries older than 90 full days into a new private `audit-<timestamp>-<suffix>.jsonl`. Accepts 1–36500 days and prints the count. Use one gateway version for all writers. Audit exports and Vanta counts read a snapshot of the active log only. Retry rotation when readers finish. Invalid JSON, missing timestamps or incomplete lines abort before replacement. Archiving serializes writers and uses extra disk space. An interruption after archive creation can leave duplicates. Review archives separately and apply your own off-site retention policy. No scheduled deletion.
- For a trusted external SAML service provider, use a dedicated HTTPS origin. In `sso.json` set `proxy_secret` to an independent random secret of at least 32 characters and `domains` to an exact allowlist such as `["example.org"]`. Run `spacelibre-gateway sso-link "$dir" alice alice@example.org`. This disables token sign-in for the linked account. After proxy authentication enter the account and any TOTP, leaving the token blank. Use `sso-unlink` and rotate the token to revert.
- The proxy must verify SAML signatures, recipient, time, replay protection and email ownership. Strip client-supplied `X-Spacelibre-Proxy` and `X-Spacelibre-Email`. Inject the secret and verified address only into authenticated WebSocket upgrades and API requests. Never expose the secret to browsers or logs. A basic reverse proxy alone is insufficient. Revoke or disconnect existing sessions after IdP logout.

## Direct SAML 2.0 login

The gateway can act as a service provider using SP-initiated HTTP-Redirect and HTTP-POST responses. This mode excludes proxy identity mapping. Start on a test site and retain local administrative access.

1. Set a dedicated HTTPS origin. Place `saml.json` such as `{"issuer":"https://idp.example.org/metadata","domains":["example.org"]}` and administrator-controlled IdP metadata `idp.xml` in the private directory. Independently check the entity ID, login URL and signing certificate. The local metadata file is the trust anchor. The gateway neither downloads trusted metadata automatically nor verifies the signature of this file. Recheck and replace it on certificate rotation and restart.
2. For SP credentials place matching PEM files `sp.crt` and `sp.key` there. Keep the key private. Import `https://ssh.example.org/saml/metadata` into the IdP and use that URL as the SP entity ID. Set `https://ssh.example.org/saml/acs` as the reply URL. Sign the response or assertion. Use a unique verified employee email as NameID. The form limit is 512 KiB. Exclude response bodies and cookies from logs.
3. Link an existing account with `spacelibre-gateway sso-link "$dir" alice alice@example.org`. Choose SAML SSO, authenticate and submit the local account and any TOTP within two minutes. Redirect requests last five minutes. Each ticket permits one attempt. Use a system browser on mobile.
4. [saml-rs](https://docs.rs/saml-rs/0.10.0/saml_rs/) verifies responses. Requests, tickets and replay state stay in one process. Route all steps to that process. Active sessions follow local grants, IdP expiration and gateway limits. Signing out of the terminal leaves the IdP session active. There is no IdP-initiated single logout or SCIM provisioning. Revoke departing users at the gateway too.

## API Bridge and Ansible

POST JSON to `/api/v1/hosts` or `/api/v1/inventory` with `account`, `token` and optionally `otp`. Responses contain accessible targets with SSH username and port. These read-only APIs accept trusted proxy SSO but cannot consume browser SAML tickets. Limit requests to 4096 bytes. Keep credentials out of URLs, scripts and logs.

Administrators can use `spacelibre-gateway inventory "$dir" alice > inventory.json` to produce dynamic inventory output. Ansible uses SSH credentials from its control node. Protect the exported host list.

For direct inventory calls set `SPACELIBRE_API_URL` to a bare HTTPS origin (local tests allow `http://127.0.0.1:8787`), `SPACELIBRE_ACCOUNT`, `SPACELIBRE_TOKEN` and, when required, `SPACELIBRE_OTP`. Inject secrets at runtime. Each TOTP permits one request, making this mode unsuitable for unattended jobs with TOTP.

```sh
spacelibre-gateway --list
spacelibre-gateway --host ssh_dev
ansible-inventory -i /usr/bin/spacelibre-gateway --list
```

## Mobile clients

Deploy a reachable HTTPS gateway first. Mobile clients run the same Rust WASM app with touch arrows, Tab, Esc and Ctrl+C. Only use a trusted gateway. It can see input and output and runs the SSH process. Screen locking, switching apps or OS eviction can break connections.

- Android 10+ needs a current system WebView and the `*-android-preview.apk` from Releases. Each preview uses a temporary signing identity. Back up vault keys before removing a previous preview if signatures differ.
- Android, iPhone and iPad can use a browser or Home Screen shortcut. Use the browser for external identity redirects.
- On Apple Silicon with Xcode and an iOS 16+ simulator, extract `*-ios-simulator-arm64.zip` and run `xcrun simctl install booted Spacelibre.app` then `xcrun simctl launch booted cn.spacelibre.ssh.preview`. This build cannot run on a physical iPhone. Store and TestFlight distribution are unavailable.

Enter an origin such as `https://ssh.example.org`. Use an ASCII hostname or IPv4 address, optional HTTPS port and a device-trusted certificate. Serve from the root. Omit credentials, paths, query strings and fragments. Check the hostname at the top. Save edits before pressing × to disconnect. Cross-site redirects and downloads are restricted. Archive a redacted log to an encrypted vault for desktop access.

Use `npm ci` and `node tests/mobile.mjs` in the repository root for Chrome locale tests. After building the gateway and launcher, run `node tests/mobile-https.mjs` with OpenSSL for HTTPS, WSS and vault tests. Android uses JDK 17, SDK 35 and Build Tools 35.0.0 with `bash mobile/android/build.sh`. On an Apple Silicon Mac with Xcode use `bash mobile/ios/build.sh`.

## Optional services

Run management commands locally on the gateway machine. Supply credentials only to the processes that need them. Keep cloud management keys out of the long-running `serve` environment. In the examples, `"$dir"` is the private directory. Replace accounts, hosts, domains and plans. Check changes in a test environment before granting production access.

### Cloud hosts

- With a read-only `DIGITALOCEAN_TOKEN` run `spacelibre-gateway do-list "$dir"` to list [Droplets](https://docs.digitalocean.com/reference/api/reference/droplets/) with public IPv4 addresses. Up to 100 pages are read. Use `spacelibre-gateway do-grant "$dir" alice do-12345 operator` to recheck and grant one instance. No bulk import or cloud-side changes occur.
- For AWS use [EC2 describe-instances](https://docs.aws.amazon.com/cli/latest/reference/ec2/describe-instances.html) JSON from a trusted administrator, up to 16 MiB. Run `spacelibre-gateway aws-list "$dir" ec2.json` then `spacelibre-gateway aws-grant "$dir" ec2.json alice i-0123456789abcdef0 operator` for a running instance. Public IPv4 takes priority over private IPv4. Check reachability.
- These single-host imports use addresses and labels with port 22. Duplicate IDs are rejected. Verify changed addresses, revoke old grants and regrant. Verify the SSH fingerprint independently on first connection.

### Multi-cloud synchronization

On the gateway machine sign in to the official [AWS](https://docs.aws.amazon.com/cli/latest/reference/ec2/describe-instances.html), [Azure](https://learn.microsoft.com/en-us/cli/azure/vm) or [Google Cloud](https://docs.cloud.google.com/sdk/gcloud/reference/compute/instances/list) CLI. Keep the account, region and project fixed. DigitalOcean uses a read-only token. Provider names are `aws`, `azure`, `gcp` and `do`.

```sh
spacelibre-gateway cloud-list "$dir" aws
spacelibre-gateway cloud-plan "$dir" aws alice operator i-abcdef,i-123456
spacelibre-gateway cloud-sync "$dir" aws alice operator i-abcdef,i-123456
spacelibre-gateway cloud-watch "$dir" aws alice operator i-abcdef,i-123456
```

List shows IDs, names and addresses. Plan previews changes without writing. Sync updates managed addresses for an account and provider, revokes stopped or unselected managed hosts, and preserves manual grants. Passing `-` clears managed hosts for that provider. Watch runs immediately and every five minutes until stopped. Failed queries preserve previous grants. A successful empty result revokes the corresponding managed access. Adjust the watcher before revoking individual hosts to prevent re-granting them. Grant changes disconnect active users. Verify changed fingerprints.

An optional final argument reads a trusted local snapshot in the format of `aws ec2 describe-instances --output json`, `az vm list --show-details --output json`, `gcloud compute instances list --format=json` or a response with a `droplets` array. Snapshots are static.

### Vanta and local AI

Set `VANTA_ACCESS_TOKEN` or supply `VANTA_CLIENT_ID` and `VANTA_CLIENT_SECRET` for per-command [OAuth access](https://developer.vanta.com/docs/quickstart/manage-vanta). Reads need `vanta-api.all:read`. Evidence submission also needs `vanta-api.all:write` and `vanta-api.documents:upload`.

- Use `vanta-tests "$dir"` and `vanta-report "$dir"` to page through [pending tests and failures](https://developer.vanta.com/docs/guides/query-test-results-and-filter-for-failing-resources). Lists exceeding 100 pages fail.
- List documents with `vanta-documents "$dir"`. Review the last 24 hours with `vanta-summary "$dir"`. Counts exclude accounts, hosts and commands.
- Following the [evidence workflow](https://developer.vanta.com/docs/guides/upload-a-document), use `spacelibre-gateway vanta-upload "$dir" DOCUMENT_ID --summary` to upload a fresh summary draft. Alternatively supply a reviewed PDF, JSON, CSV or PNG up to 16 MiB. Confirm permission to share. Submit separately with `spacelibre-gateway vanta-submit "$dir" DOCUMENT_ID`. This changes the actual tenant and performs no remediation.

`spacelibre-gateway ai "$dir" MODEL < question.txt` sends up to 16 KiB from standard input to an installed local [Ollama](https://docs.ollama.com/api/generate) model on loopback port 11434. In PowerShell use `Get-Content -Raw question.txt | spacelibre-gateway ai $dir MODEL`. The command prints the answer without reading terminals, vaults or tickets or executing generated commands. Remove secrets first.

### Terminal AI assistant

Create `ai.json` in the private directory, for example `{"provider":"ollama","model":"local-model","accounts":["alice"],"daily_limit":20}`. After sign-in, open AI from the host sidebar. Type a question or explicitly copy selected terminal text to a draft. Review, redact and confirm the model before sending. No automatic screen capture, vault access or command execution occurs. Responses are plain text. Closing the panel clears the local draft and answer. Sent requests cannot be recalled.

- Local [Ollama](https://docs.ollama.com/api/generate) uses loopback, default port 11434. Use numeric `port` to change it and select an installed trusted model.
- For cloud processing choose `openai`, an authorized text model and `OPENAI_API_KEY` in the gateway process's secret environment. The draft goes to the [Responses API](https://developers.openai.com/api/docs/guides/text) with `store=false`. Check provider retention, compliance and costs. Unlisted accounts have no access.
- Set `daily_limit` from 1 to 10,000 per account and UTC day. A failed model request still counts after charging quota. Questions are limited to 16 KiB and answers to 32 KiB. Up to four requests run concurrently without blocking terminal traffic. Audit entries contain account and provider only. Sign in again after model or access changes.

### Subscriptions

Subscriptions are optional. Use test keys and test price IDs in test mode. Set `STRIPE_SECRET_KEY`, `STRIPE_PRICE_ID` and `SPACELIBRE_RETURN_URL` (your HTTPS return page) for administration. **Live checkout can create a real subscription and incur charges.** Check pricing, taxes, refunds, renewals and cancellation before launch.

1. `spacelibre-gateway billing-require "$dir" alice` suspends access and issues a new binding code. Apply only to intended accounts. For existing subscriptions migrate by manual sync first.
2. Configure [Stripe snapshot events](https://docs.stripe.com/billing/subscriptions/webhooks) at the HTTPS endpoint `/api/v1/stripe/webhook` for `customer.subscription.created`, `updated`, `deleted`, `paused` and `resumed`. Preserve the raw body and Stripe-Signature. Give the listener a separate `STRIPE_WEBHOOK_SECRET`, `STRIPE_WEBHOOK_MODE` set to `test` or `live`, and the same `STRIPE_PRICE_ID`. Keep the payment API secret out of that process. Restart with an external HTTPS origin. The gateway checks [signatures](https://docs.stripe.com/webhooks), a five-minute window, mode, account, binding code, subscription and customer. Older events are ignored. Same-second conflicts favor suspension. Later events cannot restore a canceled subscription.
3. Run `spacelibre-gateway checkout "$dir" alice` to create a [hosted checkout](https://docs.stripe.com/api/checkout/sessions/create). Give the URL only to the intended user. Repeated calls may create multiple sessions. Matching active or trialing subscriptions update expiration through callbacks. Paused, overdue or canceled access ends at the next authorization check.
4. Run `spacelibre-gateway billing-sync "$dir" alice sub_XXXXXXXX` to bind or reconcile an existing subscription. After binding, `billing-watch "$dir" alice` checks hourly until stopped. Network failures do not extend access. Reconcile missing events and conflicting timestamps manually.
5. Configure the [customer portal](https://docs.stripe.com/api/customer_portal/sessions/create). Use `billing-portal "$dir" alice` for a short-lived link for the verified customer only. Stripe settings control available actions, including payment methods, invoices and cancellation. Merchants remain responsible for payments, taxes, refunds and support.
6. `billing-reset "$dir" alice` clears the local binding while keeping the account suspended. `billing-off "$dir" alice` removes the local requirement. Neither cancels Stripe charges. Handle the original subscription at Stripe first.

### Support queue

Users can create P1, P2 and P3 tickets, follow up, close or reopen them. Users see their own tickets. Administrators and authorized agents see the entire queue. Text is readable in the private directory. Exclude passwords, keys and payment details. Each account may have eight open tickets and 100 retained records, pruning oldest closed tickets first. Each ticket holds 64 follow-ups and replies totaling at most 32 KiB. Upgrades preserve the last known legacy reply. Missing history cannot be recovered.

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

Agent privileges cover the gateway. Grant sparingly. Sign in again to claim, reply, requeue or close. Administrators use `ticket-assign` with an agent name or `-` to unassign. Revoke with `support-agent "$dir" bob off` and reassign pending work. Each page has six tickets sorted by reply deadline. Refresh to see changes.

Default response targets are 60, 480 and 1440 elapsed minutes. Override with `support.json` such as `[30,240,720]` in the private directory, each value from 1 to 43,200 minutes. Changes affect new timers. Replies pause a timer. Follow-up or reopening restarts it. Further messages do not postpone an existing deadline. Targets are internal. The project supplies neither support staff nor a contractual SLA.

Outbound alerts are off by default. Preview overdue tickets with `support-alerts`. Give a separate notification process `SPACELIBRE_SUPPORT_URL` and a `SPACELIBRE_SUPPORT_TOKEN` of at least 24 characters. Use `support-notify "$dir"` for one HTTPS POST round or `support-watch "$dir"` for checks every minute. Bearer-authenticated requests include the event, owner, ID, priority, assignee and due time. Ticket bodies are excluded. Successful alerts are marked sent. The watcher retries failures. Use one process, deduplicate by owner, ID and due time, and stop the process to stop alerts.

## Development and testing

Use Node.js 24, stable Rust and the locked wasm-bindgen CLI version in the repository root.

```sh
npm ci
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.129 --locked
npm run gateway
npm run test:web
```

The build embeds `web/dist` into `web/target/release/spacelibre-gateway` (with `.exe` on Windows). Static hosting alone cannot provide SSH. Tests use Chrome, Python, Paramiko, temporary directories and a loopback SSH fixture. They compare the binary's help and version with the documentation.
