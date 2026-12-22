---
name: spacelibre-ssh
description: Operate spacelibre SSH desktop terminals, SSH profiles, keys, tunnels and SFTP. Use for user workflows and connection troubleshooting.
---

# spacelibre-ssh

[简体中文](SKILL.zh-CN.md)

Start with [the feature matrix](https://github.com/spacelibres/spacelibre-termius/blob/main/docs/features.md) and the matching [connection guide](https://github.com/spacelibres/spacelibre-termius/blob/main/README.md). Confirm OS, running version, workspace and whether this is a desktop or browser session. Use the embedded terminal only for the named account and endpoints in scope.

- Select Device sync on the desktop. Paste the single-use password only at https://termius.spacelibre.cn/quick within five minutes. There is no invitation or registration step. New devices use a read-only temporary browser view for up to eight hours. Pairing an existing account is optional. For account binding stop temporary sync and choose Generate password, then approve from the signed-in portal. Never request passwords in chat. Sync only approved SSH profiles. Keep gateway SSH and administration on the normal sign-in path.
- Inspect Settings → SSH engine and the import preview. Check aliases, effective port, identity order, proxy, jump chain and host-key alias. Inspect the public certificate and independently compare CA and dates. Stop on unexpected host keys. Verify rotation through an independent channel before changing a specific trust record.
- For interactive sessions select the profile, confirm the host and test one terminal first. Split, duplicate or save a workspace as needed. Keep broadcast off at authentication prompts. Review pasted commands, snippets and history. Logs, clipboard and exports may contain secrets. For shell, serial and forwarding tasks check local permissions, listen address and direction. Confirm the intended listener closes when the tab ends.
- Right-click a selection to copy and clear it. Without a selection, right-click pastes. Confirm multiline text and check broadcast mode. From 0.0.45 the updater can use the website during GitHub outages. For older offline clients use https://termius.spacelibre.cn/downloads once.
- In SFTP verify both endpoints and paths. Test a small file first. Use the folder arrow for trees, verify bytes when needed and opt into a saved queue before starting. Reconnect to the same folders and confirm resume. Preserve conflicting files and staged copies. Validate counts, sizes and content before removing any source. Check [troubleshooting](https://github.com/spacelibres/spacelibre-termius/blob/main/docs/troubleshooting.md) for missing runtimes or launch failures.

Report verified results separately from browser limits and hardware checks.
