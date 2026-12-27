# Feature coverage and verification

**English** · [简体中文](features.zh-CN.md) · [Wiki](https://github.com/spacelibres/spacelibre-termius/wiki) · [Downloads](https://github.com/spacelibres/spacelibre-termius/releases/latest)

The Windows reference was Microsoft Store package `Crystalnix.Termius` 10.4.1.0 x64, checked on 2026-12-20. The [Windows overview](https://www.termius.com/free-ssh-client-for-windows) and [feature list](https://termius.com/pricing) vary by plan and date. No account data or implementation was imported. This table covers independent tests of spacelibre SSH. It does not establish full parity.

The 2026-12-21 review used [Termius workspaces](https://termius.com/blog/workspaces-focus-without-losing-context), [Windows Terminal panes](https://learn.microsoft.com/en-us/windows/terminal/panes), [prompt integration](https://learn.microsoft.com/en-us/windows/terminal/tutorials/shell-integration) and [iTerm2](https://iterm2.com/documentation-shell-integration.html) as references for layouts, duplication and prompt navigation. See [desktop usage](../README.md#first-connection).

## Desktop pairing and records

[Device sync](web.md#device-sync) starts with no uploads. Personal sync generates a desktop login and backs up saved SSH passwords with client-side encryption. Restoring on another desktop adds missing hosts without uploading its profiles or overwriting existing matches. Keys and host trust stay local. Eligible public hosts are available without review, with SSH verification and authentication intact. Click Quick sign-in once to sign in through the default browser. The desktop uses a separate one-time password without reading or writing the clipboard. Choose automatic synchronization for all current and future SSH hosts or approve specific profiles. The desktop protects its key and choice in `device.bin`. Recover a personal space with its private recovery code. Web SSH reuses Quick sign-in and restores the workspace on reload. Ordinary paired members can use their assigned hosts. Personal PCs and ordinary paired members can request access from Device sync or the Web SSH sidebar while shells are active. They can cancel pending requests and withdraw approvals in Device sync. Web SSH updates the host list in place and ends only shells whose grant changed or disappeared. Administrators can approve, decline or revoke under Host access. With an administrator session in the same browser, use Approve and connect. Approval is scoped to that space and target. Quick sessions cannot replace privileged authentication or restore running shells. Windows uses ShellExecuteW, macOS uses open and Linux uses xdg-open. Rust opens a one-use loopback page for a new login and the fixed HTTPS page for a returning session. If automatic login fails, expand One-time password for manual entry.

Rust tests cover credentials, automatic sync, restoration and revocation. The desktop UI tests an unchanged clipboard and manual fallback. Rust uses httparse to check the browser request and tests wrong hosts, paths, prefetch, timeout and replay. Chromium covers automatic form submission, remembered sessions, another browser, logout, denial of ungranted hosts, SSH through a disposable local gateway and narrow RTL layout. No control of the user's clipboard or default browser is needed for these tests.

## Rust website services

Three Linux systemd units run the Rust gateway. The isolated download worker publishes a verified copy of the release on the [website](https://termius.spacelibre.cn/downloads). Offline tests simulate interrupted transport, a corrupted final archive, rollback and duplicate publication. Browser tests check all six suggested filenames without server filename headers, dark header text, six download links, RTL layout, invalid versions, right-click selection copying, single paste and rejection of multiline input. The release receiver verifies the unparsed event, repository and stable tag. Tests cover replay, malformed tags, oversized payloads and reconnects during idle detection. Windows retries transient rename errors during activation. Tests cover bounded retries and non-retryable errors. See [updates](updates.md).

## Hosted workspace

[Web access](web.md) includes invitation-only registration, role-controlled user and cluster membership management, web host and team creation, member access lookup, per-host grants and one-hour MCP access. Browser checks also exercise fresh sign-in after catalog changes, duplicate team denial and refusal to delete a delegated host. The mobile launcher suggests the hosted HTTPS origin. The browser tests exercise registration, replay denial, delegation, unauthorized calls, MCP headers, revocation and audit redaction. This is a single gateway. It does not orchestrate a high-availability fleet. Web SFTP remains unavailable.

## Desktop reliability

Palette changes update the wordmark, theme colors and favicon before the same paint. The UI suite checks the exact planet stroke in all six palettes.

- **SSH engine diagnostics** in Settings runs the installed executable with `-V`, `-Q` and an isolated `-G`. The report separates supported algorithms and built-in defaults. Null or missing lists mean the query was unavailable. It does not describe a negotiated connection or evaluate user configuration. The gateway supports the same local report.
- With **Run command only and exit**, the startup text is sent without appending a POSIX login shell. Use syntax accepted by your remote shell. A blank command opens the usual interactive session. Proxy TCP setup tries subsequent resolved addresses within a shared 15-second connect budget, excluding DNS resolution and negotiation.
- File panels render 200 rows per page. Sorting and selection cover the entire listing, which is still fetched into memory. Unknown sizes display a dash and transfers require known source size. Windows-specific reserved names apply at a Windows local boundary. Both sides still reject traversal, separators and control characters.
- **Verify each byte before publishing** rereads the source and destination after copying. This adds network traffic and requires read permission. A mismatch keeps the staged file. Resuming a legacy file at its final name writes in place. Retry requeues unsuccessful or canceled files while both folders are unchanged. Resume staged files explicitly after refreshing. By default, closing the file window clears the queue.
- **Keep unfinished queue in vault** stores one batch of names, sizes and endpoint and directory references in the desktop vault. Wait for the vault save. Return to both original endpoints and folders, review the direction and confirm resume. Recovery replans from current sources, includes newly added children, verifies bytes and never starts automatically. Discarding a queue leaves partial files on disk.
- Use the directory arrow to upload, download or relay a tree through the desktop. Limits per tree are 20,000 entries including the root, depth 48 below the root and 16 MiB of accumulated child paths and names. A single listing can still occupy memory. Links and Windows reparse points within the tree are rejected. Copy only trusted, stable directories. The operation is not atomic across files and does not mirror permissions or deletions. A conflict stops that tree. **Merge folders and verify existing files** and recovery allow existing directories, skip byte-identical files and check staged prefixes. Different files are never silently replaced. Keep source and target trees separate. No server-side `copy-data` acceleration.
- **Inspect certificate** reads the first line of a public OpenSSH certificate at an absolute path (file limit 256 KiB). The local `ssh-keygen -L` report shows type, key, CA, serial and validity. Changing the path discards an earlier inspection, even while it is running. Compare the CA fingerprint and dates independently. Inspection neither grants trust nor tests authentication.
- Before replacing edited text, the client checks the original again after closing a unique temporary file. If a competing edit is detected then, the other version stays in place and the error shows the path of the saved copy. A server without conditional writes still permits a race between the check and rename. Review the preserved copy and remove it after merging.
- The desktop limits each terminal to 16 unacknowledged output chunks. Rendering releases capacity. Reconnects discard stale generations. Vault writes run sequentially outside the window loop. Wait for pending saves before quitting. After failure, retry or explicitly discard the changes at close. A failed save also blocks update restart. Temporary files use unique names and are cleaned up after failed replacement.

## Desktop and browser

Before connecting, the desktop checks the effective options with the installed OpenSSH client (`ssh -G`). **Require a known host key** in Advanced settings enforces pre-enrollment. A strict local policy remains strict. Other modes require manual confirmation for new keys. Changed keys still fail verification. The preview reads literal fields only and never runs imported commands. A live SSH connection still uses your trusted installed configuration, including any applicable Match conditions. Checking the options may evaluate those conditions twice.

Imports keep the original Host alias, first scalar values, HostKeyAlias and ordered IdentityFile entries. The preview lists skipped directives. Review the alias and files before saving. Quick Connect and imported SSH profiles without a port use the OpenSSH port. Specify a port when using a proxy or storing a password. SSH and SFTP clear inherited port forwarding. The agent and X11 checkboxes apply only to interactive SSH. SFTP and tunnels disable both. Tunnel startup refuses extra inherited forwarding rules.

The Windows loopback suite checks staged recovery and destination conflicts. Stream tests cover truncation, growth and blocked reads and writes. Metadata checks cannot detect every same-size concurrent edit. Keep sources stable during transfer.

| Area | Available | Verification and limits |
| --- | --- | --- |
| Installation | Windows x64 NSIS and portable ZIP, Ubuntu 24.04 amd64 DEB, universal macOS PKG | Windows installation, launch and removal tested. Linux and Mac packages built and inspected in CI. Native interactions need hardware testing |
| Updates | Scheduled checks, manual check, opt-out, signature and file checks | Windows downloads, launcher handoff, lock contention and fallback tested. From v0.0.34 the desktop restarts only when idle. Open tabs, SFTP, editors, locking or save errors postpone it. Restart the gateway and reload web clients. Mobile shells update separately |
| Windows signing | Local certificate or Microsoft Artifact Signing workflow | Publisher checks tested with Microsoft and unsigned samples. Current Windows builds lack a publisher signature. From v0.0.36 both downloads have digests in the Ed25519 manifest. Migration helper requires a trusted signature. See [signing](windows-signing.md) |
| Browser | Rust WASM, account tokens, per-host grants and trust records, revocation, terminal tabs | Two-user Chrome loopback tests. Gateway sees terminal data. Password, keyboard-interactive and optional admin-managed keys on manual grants. Loopback tests cover mismatched host keys and regrant after revocation. No desktop SFTP, forwarding or local shell |
| SSH terminal | System OpenSSH, ConPTY or Unix PTY, xterm.js, reconnect, search, clipboard | Local key, password, HTTP and SOCKS5 sessions tested. WebView2 smoke test uses CMD. Full-screen remote apps need further testing |
| Reading and input | Case and whole-word search, manual marks, OSC 133 A prompts, multiline confirmation | Browser fixture covers partial and exact words on one line, prompt navigation and canceled paste. Uses existing prompt markers. No shell script injection |
| SFTP | Dual panels, internal drag, remote-to-remote copies, queue, pause, cancel, verified resume, directory creation, rename, delete, chmod, editing | Two OpenSSH sessions on one loopback server test both directions, conflict rejection, UTF-8, atomic replacement and immediate removal after delayed close. Copies wait for both file handles. Mock IPC for UI and simulated POSIX modes. Two independent loopback server processes also exercise denied reads and recovery on a fresh connection. Native drag and separate physical machines need testing. Loopback tests cover recursive copies, merge conflicts and recovery. Mock UI tests cover restoring a canceled batch. No OS drag-in |
| Other sessions | PowerShell, CMD, WSL, Unix shell, Telnet, 8N1 serial and external Mosh | CMD and fragmented Telnet negotiation tested. WSL, serial devices and a Mosh server remain unverified |
| Tunnels | Local, remote and dynamic SOCKS tabs | Bidirectional IPv4 loopback tested in Windows OpenSSH. IPv6 syntax only. Long-running remote tests pending |
| SSH options | Jump chains, agent and X11 forwarding, keepalives, SetEnv, startup commands | Mainly argument checks. Environment needs AcceptEnv. Default startup uses POSIX syntax. Command-only mode accepts the remote shell's syntax |
| Proxies | Inherited HTTP CONNECT and SOCKS5, overrides and direct access | Actual proxy subprocesses tested on loopback. No proxy authentication |
| Host library | Nested groups, inherited port, proxy, jump and identity, tags, favorites, search, duplication and import | Mock IPC checks save and inheritance. Import handles common directives for explicit hosts |
| Authentication | Key paths, SSH certificates, system agent, ssh-keygen, FIDO2 entry points and optional host-bound password | Local keys and passwords tested. Local certificate inspection tested with a temporary CA. Hardware, remote certificate login and interactive Windows prompts need manual checks |
| Host keys | OpenSSH verification, read-only known hosts, CA and revoked markers, fingerprint search and copy | First contact, rejection, trusted reconnect, changed keys and unknown noninteractive hosts tested. SHA256 checked against ssh-keygen. No trust edits, hash reversal or custom path expansion |
| Local vault | DPAPI, optional Windows Hello lock, macOS Keychain and Linux Secret Service for vault keys | Encrypted replacement, damage detection and lock transitions tested. Real PIN and biometrics need testing |
| Workspaces | Tabs, splits, resizing, duplication, focus, broadcast and saved layouts | Simulated sessions cover resize and restore. Templates save references, proportions and focus. No process recovery or arbitrary nested splits |
| Snippets | Folders, parameters, multiple destinations and optional execution | Editing and destination selection tested. No shared library or scheduler |
| History | Recent connections, explicit command saves and Tab completion | No automatic shell history capture or desktop model completion |
| Logs | Manual scrollback archives, filtering, bookmarks, plaintext and ANSI export | Simulated terminal tests. No automatic recording, replay or team retention policy |
| Appearance | Official SVG, six palettes, light and dark mode, font size and cursor | 1280×820 and 800×540 views, planet colors, dark SFTP labels and overflow checked |
| Localization | 22 languages and 23 locales including both Chinese variants | Placeholders, switching, reload, RTL (Arabic, Persian and Hebrew), splits and names tested. Native review remains incomplete |

## Self-hosted services and platforms

| Area | Tested behavior | Limits |
| --- | --- | --- |
| Personal and team vaults | Web Crypto text, manual logs, cross-browser refresh, conflicts and roles | Back up and distribute keys separately. Desktop credentials stay local |
| Collaboration | Team plus target authorization, viewing, shared input, disconnection and JSONL audit | One gateway process. No complete command recording or immutable audit store |
| API and Ansible | Read-only authorized targets and dynamic inventory JSON | No Termius private API compatibility or remote task execution |
| Account access | TOTP, direct SAML, proxy identity, domain list, token rotation and disable | Local IdP signature, expiration and replay tests. Enterprise tenants and single logout unverified. Windows Hello remains local |
| Mobile | Responsive browser, touch keys, Android preview and iOS simulator launchers | HTTPS gateway required. No offline SSH, store distribution or physical-device acceptance |
| Clouds | DigitalOcean, AWS, Azure, GCP, planning, per-instance grants, sync and revocation | Fixtures only. Requires trusted credentials, CLIs or snapshots |
| Vanta and AI | Pagination, failing resources, evidence upload and submission, summaries, Ollama and OpenAI drafts and quotas | Local fixtures. No live Vanta or hosted model acceptance. Replies never run automatically |
| Billing and support | Stripe checkout, signed callbacks, polling, portal and access limits, tickets, assignment, deadlines and notifications | Local signed events and two-account tests only. No live payment, external notification acceptance, staffed service or SLA |

See [gateway deployment and permissions](web.md).

## Verification entry points

| Component | Source | Checks |
| --- | --- | --- |
| Desktop | [Core](../src/lib.rs), [entry](../src/main.rs), [UI](../ui/main.tsx) | `cargo test --locked -- --include-ignored`, `npm test`, Windows `--smoke` |
| Web | [Gateway](../web/src/main.rs), [WASM](../web/src/lib.rs), [UI](../web/main.tsx) | Build the gateway, run `npm run test:web` and gateway Cargo tests |
| Mobile | [Launcher](../mobile/prepare.mjs), [Android](../mobile/android/MainActivity.java), [iOS](../mobile/ios/Main.swift) | `node tests/mobile.mjs`, `node tests/mobile-https.mjs` and platform builds |
| Distribution | [Updater](../updates/mod.rs), [installer](../scripts/installer.ps1), [release checks](../scripts/publish-update.mjs) | `node tests/update-channel.mjs`, publisher samples and isolated installation |

Use a controlled server for fingerprints, passwords, certificates, jump chains, keepalives and tunnel tests. Use disposable directories for ACLs. Check broadcast recipients and resource cleanup. Confirm a working unlock method before testing Hello. Use real hardware for FIDO2 and serial. Record environment, steps, expected and actual results.
