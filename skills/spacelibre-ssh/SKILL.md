---
name: spacelibre-ssh
description: Operate spacelibre SSH desktop terminals, SSH profiles, keys, tunnels and SFTP. Use for user workflows and connection troubleshooting.
---

# spacelibre-ssh

[简体中文](SKILL.zh-CN.md)

Start with [the feature matrix](https://github.com/spacelibres/spacelibre-termius/blob/main/docs/features.md) and the matching [connection guide](https://github.com/spacelibres/spacelibre-termius/blob/main/README.md). Confirm OS, running version, workspace and whether this is a desktop or browser session. Use the embedded terminal only for the named account and endpoints in scope.

- Open Device sync. On first use paste the single-use password at https://termius.spacelibre.cn/quick within five minutes. Returning browsers can resume for up to 30 days. Sync all SSH hosts automatically only when the owner approves sharing future hosts too. Otherwise use Sync selected. Save the personal PC recovery code privately before changing computers or stopping sync. Paste it on Quick sign-in or the new desktop, check recovered addresses and use Add host. Never ask for a code in chat. Open Web SSH with the active Quick sign-in session. Choose Request access from the synced row or Web SSH sidebar, even with active shells. Confirm SSH user, address and port. Stay on the page and select the host after approval. The gateway checks every three seconds. Revocation ends only the affected sessions. Operators use Host access at https://termius.spacelibre.cn/?account to verify the requester, space ID and destination before approving, declining or revoking. With an administrator session in the same browser choose Approve and connect. Never elevate a member just to approve a host. Still verify SSH fingerprints. Signing out, stopping sync and deleting the space have different scopes. On shared machines sign out of both browser logins.
- Inspect Settings → SSH engine and the import preview. Check aliases, effective port, identity order, proxy, jump chain and host-key alias. Inspect the public certificate and independently compare CA and dates. Stop on unexpected host keys. Verify rotation through an independent channel before changing a specific trust record.
- For interactive sessions select the profile, confirm the host and test one terminal first. Split, duplicate or save a workspace as needed. Keep broadcast off at authentication prompts. Review pasted commands, snippets and history. Logs, clipboard and exports may contain secrets. For shell, serial and forwarding tasks check local permissions, listen address and direction. Confirm the intended listener closes when the tab ends.
- Right-click a selection to copy and clear it. Without a selection, right-click pastes. Confirm multiline text and check broadcast mode. From 0.0.45 the updater can use the website during GitHub outages. For older offline clients use https://termius.spacelibre.cn/downloads once.
- In SFTP verify both endpoints and paths. Test a small file first. Use the folder arrow for trees, verify bytes when needed and opt into a saved queue before starting. Reconnect to the same folders and confirm resume. Preserve conflicting files and staged copies. Validate counts, sizes and content before removing any source. Check [troubleshooting](https://github.com/spacelibres/spacelibre-termius/blob/main/docs/troubleshooting.md) for missing runtimes or launch failures.

Report verified results separately from browser limits and hardware checks.
