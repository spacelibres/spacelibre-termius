# Troubleshooting

**English** · [简体中文](troubleshooting.zh-CN.md) · [Wiki](https://github.com/spacelibres/spacelibre-termius/wiki) · [Downloads](https://github.com/spacelibres/spacelibre-termius/releases/latest)

## Which file should I download?

Open [Releases](https://github.com/spacelibres/spacelibre-termius/releases/latest). On Windows x64 choose the setup EXE for a Start menu entry or extract the whole portable ZIP. On Ubuntu choose the amd64 DEB. On macOS use the universal PKG. The Android APK is a preview. The iOS ZIP runs only on an Apple Silicon simulator. Files ending in `.update`, `.signed` and `.json` belong to the automatic updater.

## Windows says the publisher is unknown

Current Windows builds do not carry an Authenticode signature. Choose **Don't run** when warned. Leave SmartScreen enabled. Compare the file's SHA-256 with the release notes to detect incomplete or changed downloads. A matching digest cannot validate the publisher. See [Windows downloads](windows-signing.md).

## A runtime DLL is missing

Check the exact filename, release and executable. Windows x64 builds from v0.0.18 link the Visual C++ runtime statically. Use a complete current package. Avoid downloading individual DLLs from third-party sites. Verify that WebView2 Runtime and the Windows OpenSSH Client are installed. If the problem persists, report the exact missing component, OS and architecture.

## Host key verification failed

Stop and ask the host administrator for the expected SHA256 fingerprint over an independent channel. Verify the address and port. Compare with the read-only **Known Hosts** view and the interactive SSH prompt. For first contact, confirm a verified match interactively before retrying a noninteractive transfer. If an existing key changed, have the administrator investigate and update the appropriate trust record only after confirmation. Gateway accounts have their own known-host files. Keep strict checking enabled.

## Why is an update waiting?

A pushed commit or tag can precede a published release. Compare **Settings → Software updates** with [Latest](https://github.com/spacelibres/spacelibre-termius/releases/latest). Allow about 15 minutes or check now. Save edits, close all session tabs and SFTP, clear search and Quick Connect and unlock the app. v0.0.34 and later restart after an idle interval. v0.0.29 through v0.0.33 need one exit and relaunch. A gateway administrator must restart the service. See [recovery](updates.md#gateway-commands-and-recovery).

## A transfer cannot resume

Reopen both directories. For a `.spacelibre-part` file, leave the final name vacant and use Resume on the source. A legacy destination must be a shorter nonempty regular file with an identical prefix. Check local hard-link support and remote SFTP v3 rename behavior. If the source size changed, refresh both panels. Confirm direction and permissions. Preserve conflicting files under different names before starting another copy. Check support for POSIX atomic replacement if text editing fails.

## Browser login or a shared terminal fails

Check the exact HTTPS origin and WebSocket upgrade on `/session`. Check the account, token, clock for TOTP and host grant. Sharing requires both a team role and a matching remote address, port and username. See [gateway access](web.md).

## Reporting a problem

Use [Issues](https://github.com/spacelibres/spacelibre-termius/issues) for reproducible, non-sensitive bugs or suggestions. Include the version, OS, installation type, steps, expected result and redacted error. Never post tokens, key files, passwords, private host details or unredacted logs. For a suspected vulnerability use an available private reporting channel before public disclosure.
