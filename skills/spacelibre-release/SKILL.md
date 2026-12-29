---
name: spacelibre-release
description: Maintain spacelibre SSH versions, GitHub Releases, update signatures, installer packages and website webhook deployment.
---

# spacelibre-release

[简体中文](SKILL.zh-CN.md)

Follow [repository rules](https://github.com/spacelibres/spacelibre-termius/blob/main/AGENTS.md), [verification](https://github.com/spacelibres/spacelibre-termius/blob/main/docs/maintenance.md) and [update operations](https://github.com/spacelibres/spacelibre-termius/blob/main/docs/updates.md). Check the active checkout and version. Update both languages, tests, manifest and lock files per verified patch. Keep annotated tags immutable. A failed integration blocks binary publication.

- End every build cycle with cleanup. Use `npm run clean:build` after manual Cargo calls or interruptions. Wait for busy profiles, retry and check that only the latest successful deliverables remain. Remove temporary test binaries.
- After Windows release verification, check the desktop, gateway and WASM files before packaging. Use `npm run publish:update` to retain the latest package set after publication. Confirm `npm run clean:build` can run twice. Leave linked worktrees and installed rollback files alone.
- Test v0.0.58 or later with an isolated profile. Close an idle window and reopen it three times. Compare the desktop PID and WebView2 handle. Test full quit, the close preference and a separate background preload without modifying the user's sign-in settings. Report cold launch and warm reopen separately.
- From v0.0.57 also measure interactive setup with a fresh Windows profile. Separate time to the Finish page from time to a visible workspace. Confirm Run reuses the hidden renderer, unchecked Run releases it without opening the vault, and silent setup skips it. Run `cargo test --locked --test install_start -- --ignored` with WebView2.
- From v0.0.56 test a Windows upgrade through an existing Start Menu shortcut. After the cached UI renders, compare the installed desktop hash to the signed manifest, check the previous launcher backup and time two direct starts. Confirm no gateway listener starts. Test busy files and disabled updates in isolation.
- Confirm the installer and integration workflows match the tagged commit. Use the authorized signing host to publish. Verify the signed manifest with the original public key, setup and portable hashes, Latest and a previous client upgrade. Distinguish package trust from publisher identity.
- Check the GitHub release webhook delivery for HTTPS 202. Confirm `/api/v1/version` at https://termius.spacelibre.cn and call MCP app_info. Inspect the three systemd units and signed channel status on the assigned server. A webhook only requests a refresh. Verify the release and wait for idle sessions before activation. Preserve accounts, trust records, operator access and the previous verified executable.
- From 0.0.45 check the website downloads page, mirror-watch and HTTPS /releases/spacelibre-update-v1.json. Click each platform download and check the saved filename and extension. Compare all public files with the signed manifest, test a GitHub outage in an isolated cache and confirm the old index stays available during synchronization. The mirror must never source itself.
- From 0.0.44 use the Rust release-hook and serve-managed commands under separate systemd identities. Verify the root-owned bootstrap before replacing it. Keep the secret with the receiver only. Confirm no active sessions before migrating service units. Run the Rust source check on the staged index.
- From 0.0.43 use SPACELIBRE_HEADLESS_GATEWAY=1 only for dedicated Linux gateways with private caches. Validate every signed file and the running gateway. Older updaters need GTK and WebKit during migration.
- For recovery distinguish DNS/TLS, origin, event signature, update manifest, download, version probe and service startup. Stop on verification failures. Never relax trust or overwrite unrelated virtual hosts.

Report source tag, published binaries, served version and observed upgrade separately.
