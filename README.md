# spacelibre SSH

**English** · [简体中文](README.zh-CN.md) · [Wiki](https://github.com/spacelibres/spacelibre-termius/wiki) · [Downloads](https://github.com/spacelibres/spacelibre-termius/releases/latest)

Manage SSH connections, keep several terminals visible and copy files between servers from a Rust desktop app. Use the optional self-hosted gateway to share terminals in a browser. The desktop app connects directly through your system OpenSSH client.

[Install](#installation) · [First connection](#first-connection) · [Web and mobile](docs/web.md) · [Troubleshooting](docs/troubleshooting.md) · [Feature coverage](docs/features.md) · [Command reference](docs/reference.md) · [Changelog](CHANGELOG.md)

Administrators can [bind a dedicated SSH key](docs/web.md#managed-ssh-identities) to a manual gateway grant with a verified host key. The browser cannot choose a key path. Interactive SSH remains the default.

The Linux [website services](docs/updates.md) run directly from the Rust gateway. The GitHub hook and the SSH service have separate accounts. No Python runtime is required on the gateway. See [implementation boundaries](docs/maintenance.md) for WebView, WASM, mobile and development tools.

## Pair a desktop

1. Open **Device sync → Personal sync** and confirm once. The desktop creates a personal login and synchronizes current and future SSH hosts, request history and encrypted saved passwords. No invitation or operator is needed. To share only host details, use **Quick sign-in** and the separate metadata controls.
2. Choose **Copy login** and keep the complete `sl1:` value in a password manager. On another desktop paste it into **Sync login → Restore on this device**. This adds missing SSH profiles without uploading that computer's other hosts. Use **Personal sync** there only if you also want uploads.
3. For [Web SSH](https://termius.spacelibre.cn/quick), click **Device sync → Quick sign-in** once. Your default browser submits a one-time password and opens the workspace automatically. Your clipboard stays unchanged. Eligible public hosts in Personal sync connect without operator review. Private and team hosts retain their access rules. Verify the SSH fingerprint and authenticate to the host. The browser cannot decrypt desktop backups. [Details, limits and legacy recovery codes](docs/web.md#device-sync).

## Website and operator skills

Open [termius.spacelibre.cn](https://termius.spacelibre.cn) for invited registration, SSH login, team and host grants and MCP access. Administrators can add a host, create a team and inspect a member’s grants from **User management**. Catalog changes require signing in again. The mobile launcher starts with this editable HTTPS address. A person with access to the gateway can see terminal data. Use only gateways you trust. Desktop connections remain local. See [registration and MCP](docs/web.md).

The [skill directory](https://github.com/spacelibres/spacelibre-termius/tree/main/skills) contains four bilingual skills for desktop and SFTP, gateway operations, MCP and release deployment. Copy the desired skill folder to your skill directory. Skills contain instructions, never credentials.

## Local MCP tools

The native gateway includes an MCP server and client. Run `spacelibre-gateway --ssh-info` to check the installed SSH engine. See [MCP setup](docs/web.md) for an account-free stdio server, opt-in host inventory and client commands. Desktop settings offer the same diagnostics. [Transfer controls](docs/features.md) include optional byte comparison and a second check before publishing remote edits.

## Installation

Use [website downloads](https://termius.spacelibre.cn/downloads) without signing in or choose your platform on [GitHub Releases](https://github.com/spacelibres/spacelibre-termius/releases/latest). The Windows installer name ends in `-windows-x64-setup.exe`. If your browser previously saved a file named `true`, download it again from the website. Files ending in `.update`, `.signed` or `.json` are for the updater.

| Platform | Download and run |
| --- | --- |
| Windows x64 | Choose `*-windows-x64-setup.exe` for a per-user installation with Start menu entries. For portable use, extract all of `*-windows-x64.zip` and open `spacelibre-termius.exe`. Install OpenSSH Client and WebView2 Runtime. The Visual C++ runtime is statically linked since v0.0.18. Uninstalling preserves your vault. |
| Ubuntu 24.04 amd64 | Run `sudo apt install ./spacelibre-ssh-*-amd64.deb` in the download directory. A graphical desktop, Secret Service and zenity are required. |
| macOS on Intel or Apple Silicon | Open `*-macos-universal.pkg` to install in Applications. Keychain is required. The package has not been notarized. |
| Android 10 or later | The `*-android-preview.apk` launcher needs a current system WebView and a trusted HTTPS gateway. |
| iPhone and iPad | Open the HTTPS gateway in Safari and optionally add it to the Home Screen. The iOS ZIP is for the Apple Silicon simulator only. |

**Windows downloads currently lack an Authenticode publisher signature.** From v0.0.36 the release page lists both downloads and their SHA-256 digests. If Windows reports an unknown publisher, choose **Don't run** and leave SmartScreen on. A matching checksum does not establish a trusted publisher. Read the [Windows signing guide](docs/windows-signing.md) before installing.

## First connection

1. Open the desktop app. Enter `user@host:22`, `ssh://user@[::1]:2222` or `sftp://user@host` in Quick Connect. For a local terminal on Windows, choose PowerShell or Command Prompt.
2. Compare the server fingerprint with one obtained independently from its administrator. Accept only a match. Stop if the host key changes unexpectedly. The **Known Hosts** view searches the current user's default `known_hosts` by hostname, algorithm, marker or case-sensitive SHA256 fingerprint. Hashed entries remain hashed. Copying a fingerprint leaves trust records unchanged.
3. Under **Hosts**, save a host and optionally select a group. Leave the port blank to inherit it. Explicit identity fields override group defaults. You can inherit the nearest HTTP CONNECT or SOCKS5 proxy, override it or select a direct connection. Use either a proxy or jump hosts. Imported OpenSSH configuration previews concrete hosts and skips wildcards, `Match` blocks and executable directives. System OpenSSH still applies local configuration when connecting.
4. Choose an existing key or generate a pair in **Keys & Identities**, then link the private key path to an identity or host. Hardware keys, WSL, X11 and Mosh need compatible devices, components or servers.
5. Save a forwarding rule and start its dedicated tab. The client requests loopback. For remote forwarding confirm the actual listener with the administrator because server GatewayPorts policy can override it. A successful tunnel can remain silent. Closing the session stops forwarding.

Before connecting, the desktop checks the effective options with the installed OpenSSH client (`ssh -G`). **Require a known host key** in Advanced settings enforces pre-enrollment. A strict local policy remains strict. Other modes require manual confirmation for new keys. Changed keys still fail verification. The preview reads literal fields only and never runs imported commands. A live SSH connection still uses your trusted installed configuration, including any applicable Match conditions. Checking the options may evaluate those conditions twice.

Imports keep the original Host alias, first scalar values, HostKeyAlias and ordered IdentityFile entries. The preview lists skipped directives. Review the alias and files before saving. Quick Connect and imported SSH profiles without a port use the OpenSSH port. Specify a port when using a proxy or storing a password. SSH and SFTP clear inherited port forwarding. The agent and X11 checkboxes apply only to interactive SSH. SFTP and tunnels disable both. Tunnel startup refuses extra inherited forwarding rules.

## Workspaces and terminal shortcuts

Split a tab, then drag a divider. With the divider focused, arrows adjust by 5%, and Home or a double-click restores equal sizes. Focus mode keeps other panes connected. **Broadcast sends keystrokes to hidden panes too.** Turn it off before typing secrets.

Save a workspace from the terminal toolbar to keep host references, local shell types, orientation, proportions and focus. Save temporary hosts first. If a referenced host or shell is missing, edit the workspace. Reopening starts fresh sessions and runs host startup commands. Duplicating a session skips its startup command. Workspace templates store neither passwords nor screen contents.

| Shortcut | Action |
| --- | --- |
| Ctrl + K | Choose a connection |
| Ctrl + T | Start PowerShell on Windows, or an absolute `$SHELL` path or `/bin/sh` on Unix |
| Ctrl + W | Close the current tab |
| Ctrl + PageUp / PageDown | Switch tabs |
| Ctrl + Alt + Arrow | Cycle through panes |
| Ctrl + Shift + Enter | Focus a pane or restore the layout |
| Ctrl + Shift + D / Alt + Shift + D | Duplicate in another tab or split the current one. Excludes serial, forwarding and key generation |
| Ctrl + Shift + F | Search by case or whole word. Enter moves forward and Shift + Enter moves back |
| Ctrl + Shift + M | Mark the cursor line |
| Ctrl + Shift + ↑ / ↓ | Jump between prompts or manual marks |
| Ctrl + Shift + P | Complete from snippets and explicitly saved history when broadcast is off |
| Right-click in a terminal | Copy the selection and clear it after success. Without a selection paste the clipboard. Multiline input still asks for confirmation. Shift + right-click leaves the native menu available. Remote mouse tracking takes precedence |
| Ctrl + Shift + C / V | Copy selection or paste. Confirm multiline text before sending |

The terminal recognizes OSC 133 A prompt markers. Manual marks work without shell integration. Each session holds up to 512 marks until the corresponding lines leave scrollback or the session reconnects. Marks track lines without recording commands.

## Transfer files with SFTP

Open SFTP from a host or SSH terminal. Select a directory to browse, click a regular file to transfer it, or select multiple files and use the queue. Hover over a remote row on the right for editing, permissions, renaming and deletion. The batch selector excludes directories and links. Use the arrow on one directory to include its subfolders. To recover after closing the window, enable **Keep unfinished queue in vault** before starting. Return to the same hosts and folders, then confirm resume. See [limits and conflict handling](docs/features.md). In the host editor, inspect a public OpenSSH certificate locally before using it.

To copy between two servers, choose a saved SSH host on the left. Check both accounts, addresses, fingerprints and directories. Drag files between panels or use the row arrows. The desktop streams data between two SFTP connections without an intermediate local file. Switch the left panel back to local for uploads and downloads. Dragging from the operating system is unsupported.

- Pause or cancel even while file reads or writes are waiting. A failed item does not stop the batch. New files use a `.spacelibre-part` suffix until size and close checks pass. Publication requires local hard links or non-overwriting SFTP v3 rename. The final commit cannot be canceled once submitted.
- To resume, reopen both directories and select **Resume** for a staging file or a shorter nonempty destination of the same name. Check direction and size. The client reads the existing prefix and compares it byte for byte before appending. This consumes bandwidth. Resuming an upload requires remote read and write access. Avoid concurrent edits.
- Text editing supports regular UTF-8 files up to 1 MiB. Saving checks the original text and requires POSIX atomic replacement. Concurrent edits can still race the rename. Replacement may change ownership, ACLs, extended attributes or hard links.

## Browser collaboration

Each desktop installer includes a gateway. Open **spacelibre SSH Web** on Windows, choose `1` to add an account, `2` to grant a host and `3` to serve the [local login page](http://127.0.0.1:8787). The [gateway guide](docs/web.md) covers other platforms, HTTPS, SAML, TOTP, shared sessions, team access, encrypted text and log vaults, auditing and [mobile clients](docs/web.md#mobile-clients).

The Rust WebAssembly client uses xterm.js. The gateway runs OpenSSH and can see terminal input and passwords. Only deploy it in a trusted environment. Quick sign-in does not enable uploads. Metadata sync excludes passwords. Personal sync can upload encrypted saved passwords with your consent. [Optional services](docs/web.md#optional-services) include Ansible inventory, cloud synchronization, Vanta, Ollama, OpenAI, Stripe and support tickets.

## Automatic updates

The first download with Windows tray restore is v0.0.59. The v0.0.58 source tag failed a dependency audit and was never published as an update. Clients on v0.0.57 can update directly. On Linux keep your existing Secret Service collection available when opening the vault.

**Fast reopen on Windows.** From v0.0.58, closing an idle window normally keeps the desktop in the notification area. Click your usual shortcut to reopen it. Right-click the tray icon for **Quit spacelibre SSH** or to turn off **Keep running in the system tray**. On a registered default installation you can opt in to **Start in the background at Windows sign-in**. No web gateway or administrator account is needed.

**First launch on Windows.** The v0.0.57 installer prepares WebView2 during interactive installation. Leave **Run** selected and click **Finish** to use the prepared window. Setup may take longer on a cold machine. Silent installation and the portable ZIP start normally when opened.

**Windows shortcuts from v0.0.56.** Keep using the original desktop shortcut. With automatic updates enabled, a verified cached desktop refreshes the standard per-user installation in the background after the window renders. The first handoff may take longer. Later launches open that version directly without starting a Web SSH server. See [scope and recovery](docs/updates.md#update-a-desktop-client).

Since v0.0.29, release builds and the gateway's `serve` process check GitHub for verified updates. On v0.0.34 or later, close all tabs, SFTP and editors, clear search and Quick Connect, then leave the desktop idle for a few seconds. It will restart when ready. Earlier clients need one exit and relaunch. From v0.0.45, network failures can switch the manifest and packages to the website. Earlier installations need one manual website download if GitHub is already unreachable. Regular gateways restart manually. The managed Linux service waits for idle sessions. Use **Settings → Software updates** to check now or disable automatic downloads.

The updater verifies an Ed25519 signature independently of Windows publisher signing. Users on v0.0.29 or later do not need a migration tool. See [updates and recovery](docs/updates.md).

## Languages and data

Choose a language from the toolbar or Settings. **System language** restores automatic selection. Desktop and web ship with **22 languages** and **23 locales**, including both Simplified and Traditional Chinese. See the [locale list](docs/reference.md). Some translations started as local machine translations and still need native review. System prompts and remote output keep their original language.

- Windows stores preferences and configuration in `%LOCALAPPDATA%\spacelibre\terminal\vault.bin` protected by [current-user DPAPI](https://learn.microsoft.com/en-us/windows/win32/api/dpapi/nf-dpapi-cryptprotectdata). This file is tied to the account. Private keys remain at their original paths. The app does not import a Termius vault automatically.
- Linux uses `$XDG_DATA_HOME/spacelibre/terminal` (default `~/.local/share/spacelibre/terminal`) and Secret Service. macOS uses `~/Library/Application Support/spacelibre/terminal` and Keychain.
- Optional Windows Hello locks the local app on launch or on demand. Ensure the PIN or biometric method remains available. Locking leaves sessions connected. There is no separate unlock mechanism or protection against a compromised OS account.
- Saved passwords require direct password authentication and host-key verification. Save again after changing user, address or port. Jump chains cannot use saved passwords. Proxy authentication is unsupported.
- Telnet sends plaintext. Use agent forwarding only on trusted hosts. Review startup commands and snippets. Manual logs can include secrets and exported files are plaintext.

## Build and verify

Use stable Rust MSVC, Visual Studio C++ Build Tools, Windows SDK, Node.js 24 and PowerShell 7 from the repository root.

```powershell
npm ci
npm run desktop
npm run release
```

Both desktop commands build frontend assets before Rust embeds them. The release executable is `target\release\spacelibre-termius.exe`. A browser opened with `npm run dev` previews the interface without desktop IPC, connections or persistence.

For full tests, install Chrome, Python 3.11+ in a virtual environment, rustfmt, Clippy and OpenSSL. Fetch complete history and tags.

```powershell
python -m pip install paramiko==5.1.0
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.129 --locked
npm run gateway
npm run test:web
git fetch --tags
./scripts/verify.ps1 -Release
```

Verification covers versions and tags, TypeScript, Rust, Clippy, WebView2, WASM, two browser users, optimized builds and EXE metadata. Loopback tests use temporary identities and known hosts for SSH, SFTP, proxies and three forwarding modes. Windows output includes third-party notices and an unsigned ZIP in `output/unsigned`.

With NSIS 3, run `./scripts/installer.ps1 -Smoke`. Windows builds use `+crt-static` and check imports with `dumpbin`. See the [platform workflow](.github/workflows/desktop.yml), [maintenance guide](docs/maintenance.md) and [repository rules](AGENTS.md). Each verified commit increments the patch by one, starting at 0.0.0. Update both languages and changelogs, run `npm run docs:sync`, stage the changes and run `npm run docs:staged`. Only an authorized signing host runs `npm run publish:update`.

## Project scope

This independent implementation uses Rust for sessions, proxies, SFTP, credentials and storage. Wry renders the embedded Preact, TypeScript and xterm.js interface. The [coverage table](docs/features.md) compares documented workflows with Termius for Windows 10.4.1.0. Feature parity is incomplete. Accounts and services are independent.

Brand assets in `ui/vi` come from [spacelibre VI](https://vi.spacelibre.cn/) [1.5.34](https://github.com/spacelibres/vi/tree/b9d766e3eb4dd8cef87d97f5792703ecab24a2b2). The logo, icon and six palettes preserve the original masks and contours. The Windows icon uses the default blue theme.
