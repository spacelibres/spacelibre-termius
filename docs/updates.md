# Automatic updates and recovery

**English** · [简体中文](updates.zh-CN.md) · [Wiki](https://github.com/spacelibres/spacelibre-termius/wiki) · [Downloads](https://github.com/spacelibres/spacelibre-termius/releases/latest)

## Local package retention

On the signing host use `npm run publish:update`. Its success hook runs the Rust cleaner with `--published` after the publisher confirms GitHub Latest. It requires ten nonempty versioned assets and an identical signed index, keeps this distribution in `output/channel-0.0.N`, and removes redundant CI archives, local unsigned copies through that version and older known release assets. Preserve local notes and later builds. The hook never removes remote releases or installed rollback files. A direct script run skips npm hooks. If cleanup fails after publication, verify Latest before retrying cleanup.

## Independent website downloads

[Download without signing in](https://termius.spacelibre.cn/downloads). The website serves the files itself. From 0.0.45, desktop and gateway updaters try the direct GitHub release, then the [website manifest](https://termius.spacelibre.cn/releases/spacelibre-update-v1.json), then the GitHub API on network failure. If the website supplies the index, the package starts there too. A reset or timeout starts a fresh attempt on the next source. The same public key, version checks, size limits, digests and startup probes apply. Never retry rejected signatures or failed integrity checks. If GitHub is already blocked on an older client, download the new installer or portable package once.

Install the supplied slssh-mirror.service with an unprivileged slssh-mirror user and group. The Rust `mirror-watch` process checks GitHub directly at startup, when the webhook advances and hourly. Late or failed publications retry after two minutes. It validates six installers or previews and three update packages against the signed manifest. A partial release cannot advance the public index. Caddy serves only `/var/lib/slssh-mirror/public` under `/releases/`. Caddy supplies a Content-Disposition attachment filename for EXE, ZIP, PKG, DEB and APK downloads. Validate the actual saved names and signed hashes after deployment. The version directories contain the nine payloads and the versioned signature. The shared index is replaced atomically after verification. Monitor free space and retain prior versions for in-flight downloads. During an upstream outage the last complete release remains available. The mirror worker and hook use the administrator-installed executable and must be maintained separately from the managed gateway.

## Website release webhook

The web UI and WASM are embedded in the signed Linux gateway. A GitHub repository webhook sends release JSON to `https://termius.spacelibre.cn/hooks/github` with TLS verification enabled. This is separate from the Actions job that checks the published channel. Verify GitHub's [HMAC signature](https://docs.github.com/en/webhooks/using-webhooks/validating-webhook-deliveries) before parsing. The receiver admits the configured repository's published stable tags only. It records an increasing patch number, never a URL or command.

Use the versioned [deployment files](https://github.com/spacelibres/spacelibre-termius/tree/main/deploy) on Linux with systemd, Caddy and OpenSSH. Install the verified 0.0.45 or newer gateway at `/opt/slssh/spacelibre-gateway` with root ownership. Provision separate unprivileged slssh, slssh-hook and slssh-mirror users. Keep the private account directory under `/var/lib/slssh/accounts` owned by slssh. Store the shared webhook secret only in GitHub and the root-only `/etc/slssh/github.secret`. Install and enable all three service units, import only the new Caddy site, validate before reload, and verify HTTPS and a signed ping. Never expose either loopback port directly.

The Rust `release-hook` handles loopback port 18788. The service manager supplies the secret through `CREDENTIALS_DIRECTORY`. The receiver bypasses the gateway cache and atomically writes the patch to `/var/lib/slssh-release/published`. Update its root-owned binary from verified packages when maintaining the host.

The Rust `serve-managed` release build checks the signed channel on startup, within six seconds of noticing a higher marker and hourly as a fallback. Late manifests and failed checks retry after two minutes. Disabling automatic updates prevents activation. It rechecks the signed candidate after a four-second idle window, claims all 64 session permits together, stops accepting upgrades and drains HTTP requests. systemd restarts it after two seconds. This single-node handoff briefly interrupts new arrivals. Verify webhook delivery, service journals and `GET /api/v1/version` separately. HTTP 202 only acknowledges receipt.

When migrating, finish sessions first, keep the old binary, replace the service units and the verified bootstrap, then reload systemd and restart all three units. Remove the temporary migration library override after upgrading from 0.0.42. For recovery stop the gateway, preserve the account directory, isolate the failing update cache and restore the previously verified executable and matching service units.

On Windows a recently probed executable can delay the final directory rename. Only that operation retries access or sharing errors 5, 32 and 33 up to six times over 2.75 seconds. Signature and integrity failures stop activation immediately.

## Diagnosing a failed update

Inspect Settings or `spacelibre-gateway --update-status`. A failed refresh keeps the candidate version when known. The optional `failure` object contains a phase, category, OS code when available, Unix time and the direct download category if the API fallback also failed. These fields exclude raw paths, URLs, credentials and error messages. Cache lock conflicts are returned to the caller without overwriting the active writer's state. An abandoned download is marked interrupted. The API request retries once after a transient connection, DNS, timeout or server error. On Windows, the updater honors explicit proxy environment variables first. Otherwise it reads the current user's enabled manual HTTP proxy for HTTPS destinations and applies simple host and domain exclusions. It does not execute PAC scripts or import proxy credentials from Windows. This is independent of host SSH proxy settings. Package requests allow up to 30 minutes each, with 60 seconds per transport read. A timed-out or reset body stream can restart on the next source in a fresh staging directory. These settings apply after upgrading to 0.0.39. Older binaries retain their original timeout until their first successful upgrade. A rejected signature, digest mismatch or failed startup probe never triggers a network retry.

For published-channel acceptance run both ignored tests explicitly from the matching tag. They use disposable storage.

```sh
cargo test --release --locked --bin spacelibre-termius published_channel -- --ignored
cargo test --release --locked --bin spacelibre-termius release_asset_api_fallback -- --ignored
```

## Update a desktop client

From v0.0.55 the Windows desktop displays a native startup indicator before it verifies cached files or waits for the previous process. Signature, checksum and single-window checks still precede vault access. Probes stay headless. An older installed launcher can delay the first handoff. Desktop network checks begin after the UI renders. The gateway keeps its existing schedule.

A Windows desktop already running in the tray stays hidden through an eligible automatic restart. It passes `--after-update --background` only to the verified, probed desktop and refreshes the original shortcut target after startup. The lock, save and session checks still apply. Quit from the tray before manually installing or replacing a running executable. Verify that reopening from the original shortcut restores a single window.

From v0.0.57 the desktop waits two seconds after the UI reports ready before its first automatic network check. A manual check is still immediate. Interactive Windows setup may load packaged UI assets earlier, but it waits for the Run action before cache selection, vault access or updates. A newer verified cache starts without setup arguments, so the user only confirms once. A normal shortcut or in-app update never runs the installer preparation step.

Since v0.0.29, release builds and the gateway service check GitHub at startup and about every 15 minutes. Programs running under one OS account share the cache, preference and recent check results. Use **Settings → Software updates** to check now or stop automatic downloads. A manual check can still download and trigger an idle restart. A prepared version can activate on the next launch.

From **v0.0.34**, the desktop checks every two seconds for a prepared update. Close all tabs (including disconnected ones), SFTP and editors, save changes, clear search and Quick Connect, unlock the application and leave it idle for at least three seconds. Clicking, typing and scrolling reset the timer. Save errors, outstanding requests, Windows Hello and active connections delay restart. When automatic downloads are off, an update prepared by another process will not restart this window automatically.

The launcher rechecks the signature, version and files and probes the new desktop. The request contains only a version number. The new window waits up to 15 seconds for the old lock. If validation, probing or spawning fails, the old window stays open. Try a manual check or reopen from the original shortcut. A running v0.0.29–v0.0.33 client needs one exit and relaunch.

Administrators schedule gateway restarts to protect other users. Reopen the browser or mobile client to load the new WASM. The browser cannot update the server. Native mobile launchers follow their own distribution channels.

## Windows shortcut after an automatic update

From v0.0.56 an enabled, non-elevated Windows x64 desktop that has rendered from its own signed cache starts one background worker. This also covers a handoff from an older updater. It checks the current user's NSIS registration and the default `%LOCALAPPDATA%\Programs\spacelibre SSH` directory. It reads the actual desktop product and version instead of the installer version. It rechecks the pinned release signature and all files, then checks the staged desktop copy against the manifest. It saves the old executable as `previous-launcher.exe.bak` in the platform cache and atomically replaces only `spacelibre-termius.exe`. The shortcut, gateway, uninstaller, vault and uninstall record stay in place.

The next launch goes directly to this version. Only newer candidates need package verification. Network checks follow rendering. Neither the worker nor normal desktop startup starts a web server. Download staging can run a short headless gateway version probe that exits without listening. The separate Web shortcut still starts the gateway.

Same or newer installations, unknown products, signed Windows publishers, linked directories, portable-only and nonstandard installations do not get overwritten. Automatic downloads must be enabled. The administrator switch below also prevents refresh. A busy destination gets bounded retries. On failure the original remains available and the next eligible cached start can retry. Other platforms keep cache activation. Test with `cargo test --locked --bin spacelibre-termius launcher` on Windows, then check the shortcut target, file hash, backup and two direct launches after a real signed update.

## First install and older releases

- **Windows x64** users can get `*-windows-x64-setup.exe` and `*-windows-x64.zip` from [Releases](https://github.com/spacelibres/spacelibre-termius/releases/latest) from v0.0.36 onward. Read the [Windows signature and checksum guide](windows-signing.md#first-download). Leave `.update`, `.signed` and `.json` to the updater.
- The historical v0.0.29 downloads and Windows binaries in `in-app-only` and `windows-unsigned` releases have no Authenticode publisher signature. Keep SmartScreen enabled. If Windows reports an unknown publisher, choose **Don't run**. Wait for a trusted helper when required. The helper recognizes official installed and portable v0.0.17, v0.0.18, v0.0.19, v0.0.23 and v0.0.28. From v0.0.29 onward use in-app updates.
- Older macOS and Linux versions without the updater need one installation of an update-capable release. Continue using the original app or command. Package managers and Windows uninstall records can retain the original version. Check the running version instead.

## Gateway commands and recovery

Run as the service account. The desktop, `serve` and `serve-managed` start automatic checks. Account administration commands do not initiate downloads.

| Command | Effect |
| --- | --- |
| `spacelibre-gateway --version` | Print the active version |
| `spacelibre-gateway --update-status` | Inspect the last check |
| `spacelibre-gateway --check-update` | Check now and stage an update |
| `spacelibre-gateway --auto-update-off` | Stop background downloads |
| `spacelibre-gateway --auto-update-on` | Resume background downloads |

To troubleshoot a cached release, set `SPACELIBRE_DISABLE_UPDATES=1` temporarily in the process environment and launch from the original installation. This skips cache activation and network checks. Unix root and processes with mismatched real and effective users skip user-directory updates. The filesystem must allow execution.

| OS | Cache |
| --- | --- |
| Windows | `%LOCALAPPDATA%\spacelibre\updates-v1\windows-x64` |
| Linux | `$XDG_DATA_HOME/spacelibre/updates-v1/linux-amd64` or `~/.local/share/spacelibre/updates-v1/linux-amd64` |
| macOS | `~/Library/Application Support/spacelibre/updates-v1/macos-universal` |

To remove a cached version, stop the gateway and all clients first, then move the specific `vVERSION` directory elsewhere. Disable background downloads to stay on an earlier version. This does not roll back data formats. The updater normally keeps two verified cached versions. Removing a cache entry does not undo a Windows launcher replacement. To return to an earlier desktop, stop the application, move newer cached releases aside and reinstall a verified earlier package with automatic downloads disabled. The single backup is for recovery and is replaced on the next promotion. Vaults live separately. Check for other users of the same account's cache before removing it after uninstalling. Check GitHub HTTPS access, disk space and permissions on failure. Keep certificate verification enabled.

## GitHub release events

The [update workflow](../.github/workflows/update.yml) uses the [release.published event](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows#release) for public stable releases. No inbound client port or external webhook server is needed. Clients poll the [signed Latest manifest](https://github.com/spacelibres/spacelibre-termius/releases/latest/download/spacelibre-update-v1.json). If the direct request and website are unavailable, the GitHub Releases API can serve the asset by numeric ID with the same signature and digest checks.

### Publish downloads and updates together

The release page lists direct downloads for every platform, both Windows SHA-256 digests and update instructions in English and Chinese. Release notes are drawn from the newest entry in each changelog. The two guides in the release notes refer to that tag.

Push the commit and annotated tag first. An authorized maintainer with the original update key runs `npm run publish:update` in a clean full clone on Windows with Node.js 24, PowerShell 7, system tar and authenticated GitHub CLI.

1. The [publisher](../scripts/release-update.mjs) checks HEAD, remote main, tag, history, documentation and a version above Latest. The workflow checks out the event commit with full history. The publisher waits up to 60 minutes for a successful tag build, downloads five archives in parallel and verifies provenance and SHA-256. Each download has 15 minutes. It reads verified ZIPs from `output/channel-VERSION` and rejects missing or duplicate members. Before a draft exists, rerun after a network failure to reuse matching archives. Use `node scripts/release-update.mjs` to prepare only.
2. Both Windows files come from one build. `node scripts/build-updates.mjs --windows-unsigned` checks setup version, description and signature state. It creates three desktop updates using the [fixed file list](../updates/files.json). The signed manifest binds the setup EXE, portable ZIP, DEB, PKG, Android preview, iOS simulator and all three update payloads. Historical `in-app-only` releases exclude both Windows downloads. Leave their attachments intact.
3. Upload these nine assets plus `.signed` and the identical `spacelibre-update-v1.json` to the draft. Check all 11 names, byte counts, [GitHub digests](https://docs.github.com/en/rest/releases/assets), version and signature before promoting to Latest. Investigate incomplete drafts. The script does not overwrite releases.
4. Check [Latest](https://github.com/spacelibres/spacelibre-termius/releases/latest) and the [event workflow](https://github.com/spacelibres/spacelibre-termius/actions/workflows/update.yml). Run `cargo test --release --locked --bin spacelibre-termius published_channel -- --ignored` for a temporary-cache download and startup probe. From an older gateway run `spacelibre-gateway --check-update` and `spacelibre-gateway --version` through the same entry point.

### Publisher-signed Windows release

Build the [signed files](windows-signing.md). Place verified DEB and PKG files from the same tag in `output`. Run `node scripts/build-updates.mjs` without arguments to check publisher and timestamp and include setup, portable ZIP and migration helper. Upload these, the three updates and signature to a draft, check and publish as Latest. The event workflow adds a missing manifest or verifies an existing one byte for byte. Repeat the acceptance checks above.

Clients pin the public key, repository, platform, version format, paths and size limits. Each file must match SHA-256. Both programs are probed before promoting the temporary directory by default. A dedicated Linux gateway from 0.0.43 can set `SPACELIBRE_HEADLESS_GATEWAY=1` in its service environment and use a separate, private XDG_DATA_HOME. It still verifies the signature, archive and every file including the desktop, and startup-tests the gateway alone. Never share this server cache with a desktop. Desktop builds ignore the setting. The supplied slssh.service enables the dedicated mode. Older Linux updaters still need GTK and WebKit to probe the first upgrade. For a fresh server extract only the gateway from a verified current package. The next launch rechecks cached files and skips damaged versions. Updates neither read nor upload vault contents.

The public key is `updates/public-key.txt`. The private key is protected with [DPAPI CurrentUser](https://learn.microsoft.com/en-us/dotnet/api/system.security.cryptography.dataprotectionscope) at `%LOCALAPPDATA%\spacelibre\release-keys\spacelibre-ssh-v1.dpapi`. Protect the publishing account and recovery material. Copying the file alone may not recover it. Never reinitialize an existing channel. Key rotation needs a transition signed by the previous key so older clients retain a trusted path.
