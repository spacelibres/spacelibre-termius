# Changelog

**English** · [简体中文](CHANGELOG.zh-CN.md) · [Wiki](https://github.com/spacelibres/spacelibre-termius/wiki) · [Downloads](https://github.com/spacelibres/spacelibre-termius/releases/latest)

Each verified milestone increments the patch by one. Dates use Beijing time. The Chinese archive retains the original release notes. English entries summarize the same versions, changes and verification limits.

## [0.0.61] - 2026-12-30

### Mandatory cleanup after each build

- Require cleanup for each build and test cycle in both repository rulebooks. Extend v0.0.60 storage separation to debug desktop, gateway, WASM and unsuccessful builds. Keep only the selected successful desktop executable and the final gateway and WASM products.
- Combine the retention work from both tags in this download. Local package rotation runs after confirmed publication.

### Verification

- Two local SSH/SFTP runs failed with a dropped sender and a closed session. Increased the existing test fixture's transport wait from 45 to 180 seconds. The focused retry and full Windows verification then passed with four build jobs and serial Rust tests. Production timeouts are unchanged.
- All three retention tests, standalone WASM cleanup and a deliberately failed build passed their checks. The failed build reclaimed its scratch files without replacing the previous binaries. Setup, uninstall and repeat cleanup passed. The desktop, gateway and WASM hashes were stable. The window appeared in 61 ms, the WebView in 2,920 ms and three restores took 58–220 ms on this run.
- Vite reported a large chunk. Other desktop platforms and the interactive npm desktop launch were not tested locally. Two live update tests and package rotation await publication.

## [0.0.60] - 2026-12-29

### Retain one local release

- Separate Cargo intermediates from final binaries and disable incremental compilation for this repository. Clean intermediate files after a successful release build or full Windows verification.
- After publication, keep the latest distribution and prune older local package copies. Preserve notes, unknown files, user installations and updater rollback files.

### Verification

- Windows release verification, both retention tests, a separate junction check, setup and uninstall passed. The two intermediate trees held 8,787 bytes after cleanup. Repeating cleanup preserved the desktop, gateway and WASM SHA-256 hashes. Setup showed the WebView 75 ms after Finish and three tray restores took 22–26 ms.
- A probe using rustc with a missing output directory failed. The command now creates it via --out-dir. Vite reported a large chunk. The two live update tests and production package pruning require publication. Other desktop platforms were not exercised locally.

## [0.0.59] - 2026-12-28

### Windows tray restore and Linux vault compatibility

- Ship the Windows tray, shortcut restore and optional sign-in preparation from the v0.0.58 source tag. That build did not ship because the lockfile audit flagged an unused asynchronous dependency (RUSTSEC-2026-0724).
- Select the encrypted synchronous Linux Secret Service store directly. Keep the previous item identifiers and data format. Refuse to replace the key when the vault path cannot be checked. CI shows the selected Linux features and audits both lockfiles.

### Verification

- RustSec checked 396 desktop and 321 web packages successfully. The first isolated Linux run lacked a default collection. After assigning the disposable session collection, both versions read each other's test vaults and the missing-key test passed twice.
- Windows release verification, docs, loopback SSH/SFTP, 23 locales, WASM, mobile launcher and setup/uninstall passed. On this PC the local installer showed the window 37 ms after Finish and the WebView at 99 ms. Three restores took 16–17 ms. Clearing Run released the preload.
- Vite still warns about bundle size. Physical keyrings, Windows sign-in and Hello hardware were not tested. Two live update checks remain for publication.

## [0.0.58] - 2026-12-28

### Keep the Windows workspace ready

- Close an idle desktop to the system tray by default. Reopen the same window from the original shortcut. Offer a full quit, a persistent close preference and optional sign-in preparation for registered installations. Restore the Windows Hello gate before revealing a protected workspace.
- Keep background updates hidden. Add a profile-scoped activation signal, uninstall cleanup and tray translations for all 23 locales. Preserve the installer preload and active-session close prompts.

### Verification

- Clippy and isolated WebView2 tests passed. Three warm opens on this PC took 36–40 ms and reused the same process and renderer. A launch during preparation took 909 ms. After the first renderer request it took 50 ms. The first build failed on digest formatting. Reusing the existing hex encoder fixed it.
- Windows release verification, docs, 23 locales, RTL, desktop and web tests, isolated setup and uninstall passed. From Finish the local installer showed a window in 49 ms and the WebView in 311 ms. Three tray restores took 29–36 ms. Clearing Run ended preparation without opening the vault.
- Vite warned about chunk size. No real Windows sign-out, sign-in registration change, hardware Hello or non-Windows desktop test here. The two live update checks require a published channel.

## [0.0.57] - 2026-12-27

### Prepare the Windows interface during setup

- Start the hidden desktop renderer while interactive Windows setup unpacks the remaining files. The checked Run action activates it. Unchecked Run discards the preparation. Silent installation skips it.
- Wait for Run before cache activation, vault access and background work. Keep a normal launch fallback. Strip installer arguments before handing off to a newer signed release.

### Verification

- Rust activation and cancellation tests, the isolated WebView2 process test and Clippy passed. An early five-second preparation limit expired on one cold run. Setup now waits for local IPC for up to 15 seconds when a renderer exists. Automatic desktop network checks start two seconds after the UI is ready.
- Six fresh Windows installations with immediate Finish clicks reached the completion page in 1.54–2.10 s. Windows appeared in 22–37 ms and the workspace in 62–87 ms after Finish, compared with 379 ms and 1.26 s in one v0.0.56 run. These are local timings. Unchecked Run exited without opening the vault. An initial harness path error was corrected before measuring.
- The normal fallback opened in 1.19 s with the preload absent. Full Windows release checks, 23 locales, isolated silent install, startup and uninstall passed. Vite warned about web bundle size. No physical non-Windows timing tests. Live update checks require publication.

## [0.0.56] - 2026-12-27

### Refresh the Windows desktop launcher

- After a signed cached desktop renders, refresh an older, unsigned default per-user installation in the background. Keep the original shortcut and a single previous-launcher backup. Subsequent launches skip the same-version handoff. No web server is required.
- Check the registered product, version, paths, signed package and staged copy. Protect signed publishers, disabled updates, newer versions and busy files.

### Verification

- Four Windows launcher tests and Clippy passed. The first run found a destination handle blocking replacement. Closing it before the atomic rename and checking file identity fixed the failure. Tests cover consecutive updates, rollback protection, tampering, opt-out and a busy target.
- An isolated v0.0.35 installation copy upgraded through signed v0.0.54 and v0.0.55 packages. Both desktop files matched their releases byte for byte. Three isolated v0.0.56 launches showed the window in 697, 47 and 34 ms and the ready WebView in 1684, 652 and 443 ms on this PC.
- Windows release checks, 23 locales and isolated install, launch and uninstall passed. Vite warned about web bundle size. No physical non-Windows testing. Published channel checks require the release.

## [0.0.55] - 2026-12-27

### Faster desktop startup feedback

- Draw the Windows icon and activity bar in the main window before cache verification, update handoff and WebView2 initialization. Keep verification intact and the window responsive during the lock wait. Report a WebView failure if the renderer never acknowledges startup.
- Read the vault in parallel with WebView startup after acquiring the window lock. Reuse the first unlocked snapshot, keep locked records out of the renderer and defer background update checks until the interface renders.

### Verification

- In six alternating isolated Windows runs, v0.0.55 painted its native indicator 71–111 ms after entering the process. Median full UI paint was 619 ms versus 603 ms for v0.0.54. This improves early feedback. It does not establish a faster full render or include delays in an older launcher.
- Rust snapshot and WebView2 smoke tests, Clippy and the 23-locale UI suite passed. A held lock allowed resize and close. An initial external timing run timed out on close, and a capture missed the icon until the measurement tool accounted for 150% display scaling. No physical Windows Hello or non-Windows desktop timing tests.
- Full Windows release checks and isolated install, launch and uninstall passed. Two handoff tests including Windows process creation showed the panel in 704 and 129 ms. A separate build withholding the ready signal reported failure and exited after 31 seconds. Vite warned about web bundle size. Published channel tests require the release.

## [0.0.54] - 2026-12-27

### One-click browser sign-in

- Choose Quick sign-in on the desktop to open the default browser and submit a hidden one-time password automatically. Leave the clipboard untouched. Keep manual entry available if the browser cannot launch.
- Bind the form to a single local navigation and the issuing port. Share password consumption with manual login, then redirect to the existing workspace using an HttpOnly cookie. Keep recovery codes, personal sync credentials and SSH authentication separate.

### Verification

- Seven desktop link and eight gateway quick tests passed. Chromium covered automatic login, refresh, manual fallback and clipboard preservation. Fixed a fixture that registered the same pending digest twice and correctly received HTTP 403.
- A temporary Rust client opened the local gateway through clean Chromium, Edge and Chrome profiles. All three entered the workspace, reloaded and lost access after revocation. The test substituted an isolated browser for the OS launch and emitted a CRT link warning.
- During the first full Windows run, npm exited with -1073740791 in the web suite. The isolated web suite and a full release rerun passed, including SSH, WASM and mobile launcher tests. The Windows installer passed runtime dependency checks, isolated setup, startup and uninstall.
- Vite warned about the web bundle size. No personal accounts, external SSH connections or physical mobile devices were used. Published channel checks require the release.

## [0.0.53] - 2026-12-22

### Personal SSH sync and encrypted password recovery

- Create a desktop login on explicit consent. Back up SSH profiles, encrypted saved passwords and request history. Restore missing profiles to another desktop without uploading its local data. Keep metadata-only sync and quick browser passwords separate.
- Enable eligible personal public hosts in Web SSH without review. Check every resolved address, pin the numeric destination, limit starts and retain SSH authentication, private network restrictions and team controls. Update both guides, operator skills and 23 locales.

### Verification

- Desktop and gateway Rust tests passed for protected credentials, ciphertext integrity, restoration, route filtering and removal. UI and browser tests passed for consent, reload and live grant changes. Fixed an unused import, a Clippy condition and a browser selector that matched two hosts.
- Full Windows release checks and isolated install, launch and uninstall passed. A separate Rust client test restored two synthetic profiles through a local gateway, checked the password in a second OS-protected vault and removed both test sessions. The temporary verifier needed the windows-rs library path and reported a CRT link warning.
- Vite warned about the web bundle size. No user credentials, real external SSH connections or physical mobile devices were used. Published channel checks require the release.

## [0.0.52] - 2026-12-22

### Review Web SSH requests while working in other terminals

- Request a saved host in the Web SSH sidebar while connected. The gateway refreshes permissions on the same socket and ends only terminals whose target was changed or removed. Select a newly approved host to connect.
- Refresh the administrator inbox automatically and check the current administrator session when switching tabs. **Approve and connect** waits for the confirmed grant. Reject mismatched quick-session bindings before acting on an old tab.

### Verification

- Rust gateway, WASM client and portal tests passed. Fixed a Rust variable name during extraction and replaced a refused hostname alias with two independent loopback SSH servers. Testing also exposed missed tab focus events, so visible locked hosts now trigger a periodic role check.
- The first Windows run hit access denied while replacing a temporary approval file. The same test passed 24 consecutive runs and the full rerun passed. The cause remains unconfirmed.
- Verified two loopback SSH terminals over one WebSocket, continued command input after revoking the second grant, same-browser administrator approval without reload, and rejection of a stale session header. Release checks covered 23 locales, mobile HTTPS, the desktop and isolated Windows setup and uninstall.
- Vite reported a main bundle above 500 kB. Production approvals, users’ SSH hosts and physical phones were not tested. Signed channel and mirror checks require the published release.

## [0.0.51] - 2026-12-22

### Request and approve Web SSH hosts in the browser

- Request access from Device sync or the idle Web SSH sidebar, see status, cancel or withdraw. Administrators can approve, decline or revoke under Host access and use Approve and connect in the same browser.
- The Rust gateway checks session scope, exact bookmarks, limits, expiry and stale decisions. New approvals leave existing connections intact. Update 23 locales, operator skills and both guides.

### Verification

- Clippy, five quick-session Rust tests, WASM and gateway builds, portal, MCP and browser tests passed. Covered two-browser requests, cancellation, refusal, denied self-approval, expiry, stale decisions, direct approval, loopback SSH and live revocation. Fixed a Rust borrow error and a multi-tab test context error before rerunning. Vite reported a main script over 500 kB.
- Documentation, Windows release checks, SSH/SFTP, desktop, 23 locales and RTL, mobile launchers, runtime checks and isolated install, startup and removal passed. Two channel checks require publication.
- No user hosts, production administrator approvals or physical phones were tested.

## [0.0.50] - 2026-12-22

### Open Web SSH directly after Quick sign-in

- Reuse a valid session from both Web SSH entry points. Reload the workspace, return to Device sync and see which hosts need approval without another website login.
- Separate terminal-only permissions from account operations in the Rust gateway. Recheck sessions and grants. Support operator-approved personal PC targets and ordinary paired members' existing grants. Preserve SSH fingerprint checks and authentication. Update both guides and operator skills.

### Verification

- Quick-session Rust tests, gateway build, MCP, portal and browser tests passed. Coverage includes personal and paired sessions, reload, logout, revocation, permission denial, 360 px RTL layout and a live loopback SSH shell. Fixed an unnecessary unwrap flagged by Clippy and passed the rerun. The version check correctly rejected the unfinished version before this entry was added.
- Documentation checks, Windows release verification, desktop and WASM tests, 23 locales, SSH/SFTP, runtime dependency checks and isolated install, launch and uninstall passed. A temporary profile cleanup warning cleared with the staging directory. The two published-update checks require the public release.
- No user hosts, external enterprise identity providers or physical phones were tested.

## [0.0.49] - 2026-12-22

### Stay signed in, recover SSH hosts and connect from the browser

- Persist separate, revocable browser sessions and server-side personal records. Remember desktop sync choices, support automatic sync for all saved SSH hosts and request history, and let another browser or PC restore records with a private recovery code.
- Open Web SSH from a saved row using the gateway account's exact host grant. Record browser requests even without a desktop. Keep secrets out of bookmarks. Update 23 locales, operator skills and the bilingual guides.
- Give hosts and connection history the full width after sign-in, with search, sticky headers and a mobile layout.

### Verification

- Passed the Windows release suite, SSH/SFTP, WASM, 23 locales, HTTPS mobile launcher and isolated NSIS installation, launch and uninstall. Two independent gateway processes retained the test account, desktop, browser, host and history. Chromium checked recovery, denied and granted Web SSH and both themes with 13 hosts and 31 requests.
- Initial compilation, concurrent desktop test state and unexpected browser permission responses were fixed and retested. GitHub builds, production checks and the 0.0.48 upgrade await publication. Windows publisher signing, Apple notarization and physical mobile devices were not verified.

## [0.0.48] - 2026-12-22

### Open the browser for one-time device sign-in

- Open a dedicated browser page from Device sync and copy a single-use password. Paste to sign in automatically without registering, an invitation or an account token. Keep unpaired devices in separate temporary spaces and honor existing pairing scope. Retain ordinary sign-in and SSH authorization.

### Verification

- Passed focused Rust tests for guest isolation, single use, expiry, logout and paired-device revocation. Passed the Windows release suite, SSH/SFTP, WASM, 23 locales, mobile HTTPS and isolated NSIS installation, launch and uninstall. Chromium exercised a fresh session and automatic submission. Desktop UI tests simulated clipboard and browser requests. Hosted CI, production sign-in and upgrade checks await publication. No publisher signature, Apple notarization or physical mobile acceptance.

## [0.0.47] - 2026-12-22

### Pair desktops and sync selected SSH hosts and connection requests

- Generate a single-use password on the desktop. Confirm OS and source IP on the signed-in site. Resume a protected, time-limited pairing after restart. Merge selected SSH hosts and request times by user, address and port with separate gateway grants, revocation and clearing.

### Verification

- Passed focused Rust tests for peer information, single redemption, consent, Windows protected restart, account isolation, merging and revocation. Passed the Windows release suite, including 23 locales, WASM, MCP, SSH/SFTP, mobile HTTPS, and separate isolated NSIS setup, launch and uninstall. Used disposable accounts. Hosted CI, site activation and upgrade checks await publication. No Windows publisher signature, Apple notarization or physical mobile acceptance.

## [0.0.46] - 2026-12-22

### Preserve website installer names and dark navigation contrast

- Set explicit versioned download names on [the website](https://termius.spacelibre.cn/downloads) and in Caddy attachment headers. Make the portal navigation and sign-in links readable in dark mode.

### Verification

- Chromium initially saved the 0.0.45 download as `true`. The corrected production header preserved the Windows filename and signed digest. A mocked body was canceled in browser tests. A real local response without a filename header passed for six names. One release SFTP loopback test timed out. The focused test and the entire unmodified Windows release suite then passed, including both SFTP builds, portal contrast, SSH, MCP, WASM, mobile HTTPS and isolated installer checks. Hosted CI, mirror activation and a website-only 0.0.45 upgrade await publication. No Windows publisher signature, Apple notarization or mobile hardware acceptance.

## [0.0.45] - 2026-12-22

### Website downloads, fallback updates and right-click clipboard

- Offer [direct website downloads](https://termius.spacelibre.cn/downloads) without sign-in. Publish only complete signed releases with a separate Rust service. Use the website for desktop and gateway updates when GitHub is unreachable. Older clients without GitHub access need one manual download.
- Right-click to copy and clear a selection or paste plain text in native and browser terminals. Preserve multiline confirmation, read-only guests and application mouse tracking. Shift keeps the usual menu.

### Verification

- Offline tests covered source switching, rejection of invalid releases and preservation of the previous catalog. Browser tests checked right-click actions, six links, invalid versions and RTL layout. Windows release checks including SSH, SFTP, MCP, WASM, mobile HTTPS, isolated install, startup and uninstall passed. Hosted CI, public mirror and offline-from-GitHub upgrade checks await release. No Windows publisher signature, Apple notarization or physical mobile acceptance.

## [0.0.44] - 2026-12-22

### Rust website updates and Windows cache activation

- Run the website release receiver and managed gateway directly in Rust. Replace both Python services and their webhook test. Keep separate credentials and use active WebSocket permits to prevent a restart during a session. See the [migration steps](docs/updates.md).
- Check the Rust source policy in the commit hook and CI. Document remaining WebView, WASM, mobile and toolchain dependencies. Retry temporary Windows file locks only during final activation.

### Verification

- The previous Windows channel check failed twice with error 5 during activation. The retry change passed that live check and API fallback against 0.0.43. Rust policy, deployment and retry tests, full Windows release checks, SSH and SFTP, WebView, WASM, mobile HTTPS, MCP and isolated install, launch and removal passed. Hosted CI, Linux migration and 0.0.44 live checks await push and publication. No Windows publisher signature, Apple notarization or mobile hardware acceptance.

## [0.0.43] - 2026-12-22

### Web host and team setup, dedicated Linux gateway updates

- Operators can create a host or team in [User management](docs/web.md), list member grants and remove unused manual hosts. The operator signs in again after changing their own catalog. Protect existing team vaults and refuse deletion while matching delegated hosts remain.
- The dedicated Linux gateway mode startup-tests the gateway without loading desktop libraries. Archive signatures, every file hash and desktop verification remain enforced. Use a private service cache. Update operations and gateway skills in English and Chinese.

### Verification

- The browser created a host and team, signed back in, rejected a duplicate team and checked grants and deletion denial. Both Clippy runs passed. Windows full release checks, verified SSH and SFTP, gateway-only startup selection, MCP, WASM, mobile HTTPS and isolated install, launch and removal passed. Hosted CI, site activation and both live channel tests await push and publication. No Windows publisher signature, Apple notarization or physical mobile acceptance.

## [0.0.42] - 2026-12-21

### Web portal, SSH user management and hosted MCP

- Open [termius.spacelibre.cn](https://termius.spacelibre.cn) to register by invitation, sign in to authorized hosts, manage users and team access or issue scoped MCP tokens. Mobile users can change the suggested gateway. Include four bilingual operating skills and an authenticated GitHub release webhook for the web gateway.
- Also includes the native MCP server and client, SFTP recovery and folder copying, SSH diagnostics, certificate inspection, managed identities and audit archives from the source-only v0.0.39–41 tags. Fix Windows Python 3.13 SFTP fixture path handling without weakening the root path assertion.

### Verification

- Earlier hosted tests found UI timing and virtual-root issues. Local Python 3.13 SFTP, webhook authentication, operator permissions, registration, token revocation and four skill validations passed. Windows release checks, Clippy, SSH and SFTP, MCP over stdio and HTTP, multi-user WASM, mobile HTTPS, runtime checks and isolated NSIS launch and removal passed. GitHub webhook ping returned 202, unsigned requests 403. Hosted CI, public-site activation and two live update tests await push and publication. No Windows publisher certificate, Apple notarization, physical mobile or hardware-key tests.

## [0.0.41] - 2026-12-21

### MCP server and client, managed SSH keys and recoverable SFTP

- This version includes the stdio MCP server and client, recoverable folder transfers, certificate inspection and audit archiving from the two source-only tags. Windows hosted UI checks held back both earlier downloads. See [MCP and gateway setup](docs/web.md).
- Bind a dedicated SSH key and pinned host to a manual gateway grant. Reject a changed host key without a password fallback. Revoking a grant clears its binding.
- Apply desktop palette and icon updates in the same paint and ignore stale certificate inspection results. Verify two SFTP server processes, denied reads, reconnection and restoration. Pin and verify the CI wasm-bindgen CLI archive.

### Verification

- Three local Chromium UI runs passed. Loopback managed login, mismatched pin, revoke and regrant, two-server SFTP recovery and the Windows CLI digest check passed. Windows release verification, docs, Rust, MCP, WASM, mobile HTTPS flows, runtime checks and isolated install, launch and removal passed. Hosted build and integration await push. Two live updater tests require publication. No tests on separate physical servers, mobile devices or hardware tokens. No trusted Windows publisher or Apple notarization.

## [0.0.40] - 2026-12-21

### Two-way MCP, recoverable folder transfers and SSH certificates

- Includes the native gateway's local MCP server and client from v0.0.39, which was tagged but withheld from binary distribution after hosted UI timeouts. See [MCP setup](docs/web.md) for stdio commands, host inventory permissions and client limits.
- Transfer directory trees by SFTP, optionally merge identical files and save an unfinished queue in the desktop vault for confirmed recovery. Inspect public SSH certificates locally. Archive old gateway audit records with `audit-archive DIR days`.
- Stabilize terminal prompt navigation during rendering. Pin the CI browser to Playwright's Chromium and allow slower hosted UI actions. Add recovery, certificate and audit rotation tests.

### Verification

- Local Chrome and Playwright Chromium UI checks passed across 22 languages. Loopback SFTP, temporary certificate and audit rotation tests passed. Windows release verification, Rust checks, MCP negotiation and failure cases, multi-user WASM, mobile HTTPS flows, and isolated NSIS install, launch and uninstall passed. Hosted integration and the two live channel checks await the push and publication respectively. No independent remote hosts, physical mobile devices or hardware keys were tested. Windows publisher signing and Apple notarization remain unavailable.

## [0.0.39] - 2026-12-21

### Two-way MCP, SSH diagnostics and transfer verification

- Add native MCP server and client commands for stdio, account-scoped inventory and local engine reports. Inspect OpenSSH capabilities in Settings, try alternate proxy addresses and support command-only sessions.
- Add optional SFTP byte comparison, paged panels, failed-item retry and late edit-conflict recovery. Separate Windows filenames from remote names.
- Bound terminal output, report lost room membership and move vault saves and WebSocket storage work off event loops. Confirm discarding unsaved changes on quit.
- Preserve sanitized update diagnostics, honor Windows manual update proxies, allow slow package transfers, retry interrupted reads and transient API failures once and separate live acceptance from local tests. Add read-only integration and dependency CI.

### Verification

- Reproduced and fixed missing ProgramData in the Windows MCP subprocess. Local stdio round trips, legacy fixture, loopback edit conflicts, proxy fallback and failed vault replacement passed. Two simultaneous 0.0.38 acceptance downloads hit the old 300-second deadline. The old gateway also reported OS error 5 once. Retrying with the system proxy activated 0.0.38 from the original 0.0.29 entry point. Added a stalled-stream fixture and a longer package budget. Initial web login timed out because the desktop epoch filter also intercepted WASM output. Scoped acknowledgments to desktop sessions and verified web login, sharing and revocation. Windows release checks and isolated setup, launch and uninstall passed. Physical Unix keyrings, sustained load and third-party MCP hosts remain unverified.

## [0.0.38] - 2026-12-21

### Desktop SSH policy and reliable SFTP completion

- Respect strict host profiles, explicitly control forwarding and preview literal host aliases, identity lists and skipped options. Use system ports for Quick Connect without a port.
- Stage new transfers, check source and destination sizes, verify partial data before resuming and observe cancellation during pending reads and writes. Include all 23 locales.

### Verification

- Reproduced pre-fix policy, import and cancellation failures. Effective SSH options, parser fixtures and six SFTP tests passed, including loopback transfers and staged recovery. Windows release verification and isolated setup, launch and removal passed. Independent servers and physical Unix desktops still need verification.

## [0.0.37] - 2026-12-21

### English and Chinese documentation

- Make English the default for the README, guides, command reference and release notes. Provide Chinese counterparts with language links, a bilingual project wiki and troubleshooting guides.
- Generate both references from source, check paired documentation in Git and ship both languages inside the existing manual files. Preserve all previous Chinese changelog entries.
- Link directly to each platform download from the bilingual release notes. Keep Windows installer and portable checksums visible.

### Verification

- Checked both changelogs, the bundled guides and 22 generated wiki pages. The Git hook rejected missing language links, one-sided documentation edits and conflicting release dates.
- Full Windows release checks passed, including Rust, 23 locales, WebAssembly, shared sessions, the mobile web launcher and update validation. A clean Windows installation, desktop and gateway startup and uninstall passed. Native mobile devices, macOS and Linux desktops and live external services were not tested locally.

## [0.0.36] - 2026-12-21

- Publish Windows setup and portable links with SHA-256 alongside existing updates and other platforms. Both files come from the same tag. The new windows-unsigned manifest covers all 11 attachments. SFTP copies now wait for both remote handles to close before reporting success.

### Verification

- Windows channel tests covered all three release formats, draft validation, missing and duplicate files, digest mismatches and both downloads from the v0.0.35 archive. Delayed SFTP close reproduced the failure, then passed three runs after the fix. Full checks, runtime imports, isolated install and uninstall passed. No production publisher certificate was available.

## [0.0.35] - 2026-12-21

- Add draggable dividers, focus and restore, duplication, workspace templates, inherited proxies and explicit direct access. Preserve grouping and identity while editing. Add panel drag and streamed server-to-server SFTP with batch controls, verified resume, prompt and manual marks, whole-word and case-sensitive search, and multiline paste confirmation.

### Verification

- Chrome covered 390 strings, 23 locales, RTL, dark labels, small windows, palettes and simulated interactions. Two OpenSSH sessions on one Windows fixture tested copying and conflicts. Rust, WASM, mobile entry, installer and v0.0.29 to v0.0.34 gateway checks passed. Separate hosts, OS file drag and hardware coverage remained open.

## [0.0.34] - 2026-12-21

- Restart a verified desktop when idle. Postpone while sessions, SFTP, unsaved work or dialogs are open. Localize the behavior in 22 languages and 23 locales. Older desktops still require one manual relaunch.

### Verification

- Windows checked the lock handoff and update integrity. Browser tests exercised restart conditions. External devices remained untested.

## [0.0.33] - 2026-12-21

- Read verified GitHub Actions ZIP archives from disk, reject invalid or duplicate members and reuse only matching archives. Deliver gateway help, documentation checks and updater corrections since v0.0.29.

### Verification

- All seven v0.0.32 jobs passed but archive extraction prevented publishing. Windows channel tests covered disk input, digest and cache behavior.

## [0.0.32] - 2026-12-21

- Restore the upgrade path from v0.0.29 and preserve annotated tags in CI by checking out the event commit.

### Verification

- The remote v0.0.31 tag and commit were checked. Documentation tests covered all three workflows that verify history.

## [0.0.31] - 2026-12-21

- Allow Ed25519-verified in-app updates without a Windows publisher certificate. Standalone Windows downloads still required a trusted signature at this stage. Correct platform and SAML documentation and add repository rules, guide checks and hooks.

### Verification

- An isolated repository exercised valid and invalid commits. Desktop, gateway, WASM, mobile and Windows packaging checks ran locally. Behavior and external service claims still require human review.

## [0.0.30] - 2026-12-21

- Introduce Authenticode signing and timestamp checks. Separate unsigned test builds from the signed release path.

### Verification

- Windows SDK signed samples and unsigned v0.0.29 files exercised publisher checks. Existing historical downloads remained unsigned. Public signing needs an approved identity.

## [0.0.29] - 2026-12-21

- Add the GitHub release event and Ed25519 update channel for Windows x64, Linux amd64 and universal macOS. Add automatic and manual checks, status and opt-out across 23 locales. Fall back to the Releases API for failed direct downloads.

### Verification

- Clients verify the manifest, sizes, digests and startup probes. Older installations need a one-time migration.

## [0.0.28] - 2026-12-21

- Introduce agent roles, priorities, queue assignment, follow-ups, close and reopen, response targets and optional overdue notifications. Preserve the previous reply. Agent permissions span a gateway.

### Verification

- Tests covered account isolation, claims, replies, reopening and overdue handling. Targets are operational settings without a contractual SLA.

## [0.0.27] - 2026-12-21

- Add per-account terminal AI using local Ollama or OpenAI. Send explicitly reviewed drafts only and never execute responses automatically. Remote providers may charge fees.

### Verification

- A simulated local model exercised visibility, submission, plain-text output and quota behavior.

## [0.0.26] - 2026-12-21

- Add a built-in SAML 2.0 service provider using locally provisioned IdP metadata. Keep account mapping and TOTP.

### Verification

- Temporary certificates and a local IdP exercised signed login and invalid responses. Enterprise tenants were not tested.

## [0.0.25] - 2026-12-21

- Add Stripe customer portals, signed subscription events, renewal, expiration and reconciliation. Run billing-sync once for existing subscriptions.

### Verification

- Local signed events covered expiration, invalid secrets, test versus live mode, subscription mismatches and ordering. No production checkout was used.

## [0.0.24] - 2026-12-21

- Add planned and scheduled inventory updates for AWS, DigitalOcean, Azure and Google Cloud. Extend Vanta with OAuth, pagination, failing resources, evidence drafts and submission.

### Verification

- Snapshot and fixture tests covered changed addresses, manual grants, revocation, pagination and evidence files. No live tenant acceptance.

## [0.0.23] - 2026-12-21

- Align Android emulator and CLI virtual device paths. Include the mobile-to-gateway HTTPS login test in release verification.

### Verification

- The isolated HTTPS check covers the browser entry, WSS and vault access.

## [0.0.22] - 2026-12-21

- Add Android 10+ preview and Apple Silicon iOS simulator packages, a gateway address screen, navigation restrictions, disconnect controls and touch keys. Load six official SVG variants from the gateway origin.

### Verification

- Temporary Android signing can require a reinstall. The simulator package cannot run on a physical iPhone.

## [0.0.21] - 2026-12-21

- Add DigitalOcean grants, EC2 import, Vanta checks, local AI, optional Stripe checkout, subscription synchronization, access expiry and support tickets. Improve mobile browser layout, keyboard handling and home screen icons.

### Verification

- Fixtures covered addresses, pricing, account and cancellation states. External cloud, Vanta, Stripe and production SAML tenants were not tested.

## [0.0.20] - 2026-12-21

- Add encrypted personal and team browser vaults, manual log sharing, shared SSH viewing and input with matching grants, TOTP, trusted proxy identity, domain policies, JSONL audit and inventory APIs.

### Verification

- Temporary users and loopback SSH tested multi-browser synchronization, incorrect keys, write conflicts, access and collaboration.

## [0.0.19] - 2026-12-20

- Wait for WebView2 startup during Windows packaging and install the runtime on CI hosts where it is absent.

### Verification

- Local isolated installation, runtime and uninstall checks were repeated.

## [0.0.18] - 2026-12-20

- Link the Windows desktop and gateway Visual C++ runtime statically. Inspect imports while building setup and portable packages.

### Verification

- Compared with v0.0.17 and checked the new installer, uninstaller and programs.

## [0.0.17] - 2026-12-20

- Add a Rust WASM browser client and embedded WebSocket gateway with bilingual administration, accounts, tokens and per-target grants. Bundle the gateway for Windows, Ubuntu and macOS.

### Verification

- Chrome and local OpenSSH fixtures exercised the gateway. Keep Windows isolated install and uninstall tests. Browser access is limited to gateway-supported authentication.

## [0.0.16] - 2026-12-20

- Honor CARGO_TARGET_DIR in Windows validation and packaging. Fix the macOS lipo command so app paths are read as inputs.

### Verification

- Reviewed native build logs and repeated Windows and platform packaging checks.

## [0.0.15] - 2026-12-20

- Fix first-time host verification for saved passwords in SSH, SFTP and forwarding. Never silently trust unknown keys, erase existing records or put passwords in command arguments.

### Verification

- Temporary ED25519 identities and isolated known-host files tested first contact, rejection, reconnection and changed keys.

## [0.0.14] - 2026-12-20

- Port the native desktop to Linux and macOS, add system shell support, protect Unix vaults with XChaCha20-Poly1305 and OS key stores, and package Windows setup, DEB and macOS builds.

### Verification

- Ran Windows desktop, browser, loopback and isolated installation tests. Native Unix interaction needed further checks.

## [0.0.13] - 2026-12-20

- Correct Windows Hello controls, deletion prompts and related wording across 19 dictionaries. Keep 22 languages and 23 locales.

### Verification

- Added checks for eight pairs of easily confused actions. Some long translations still need review.

## [0.0.12] - 2026-12-20

- Add bidirectional tests for local, remote and dynamic SOCKS5 forwarding and exercise the compiled proxy helper from OpenSSH.

### Verification

- IPv4 loopback tested. Cross-network and long-running scenarios remained open.

## [0.0.11] - 2026-12-20

- Display, copy and search SHA256 fingerprints from the default OpenSSH known-host file. Preserve hashed names and trust markers in a read-only view.

### Verification

- Compared generated Ed25519 fingerprints against Windows ssh-keygen. Tested lookup, clipboard and revocation markers at 800×540.

## [0.0.10] - 2026-12-20

- Resume an individual SFTP transfer after verifying the shorter nonempty destination prefix. Add prompts for 23 locales and fix multilingual dialog checks.

### Verification

- Loopback uploads and downloads resumed in the middle of multibyte text. Resume rereads existing bytes without a distributed lock.

## [0.0.9] - 2026-12-20

- Add multi-select SFTP queues, select all regular files, pause, resume, cancellation and batch isolation. Expand each dictionary to 362 entries.

### Verification

- Byte-stream and Windows tests covered controls. Simulated queues handled individual failures, cancellation and subsequent downloads.

## [0.0.8] - 2026-12-20

- Add 22 interface languages with 23 locales including both Chinese variants. Ship 353 offline strings and load dictionaries on demand.

### Verification

- Tested placeholders, switching, reload and two viewport sizes. Local machine-assisted translations need further native-language review.

## [0.0.7] - 2026-12-20

- Document Windows feature coverage, builds and verification levels. Check each commit against Cargo, npm, locks, tags and changelog.

### Verification

- Built from an independent checkout with spaces in its path. Local Windows x64 artifacts were unsigned.

## [0.0.6] - 2026-12-20

- Add opt-in Windows Hello verification on launch and manual lock. DPAPI continues to protect local files.

### Verification

- Rust tests covered failed and successful verification, relocking and settings changes. Real hardware requires manual testing.

## [0.0.5] - 2026-12-20

- Add command entry via Ctrl + Shift + P, Tab completion and manually archived terminal scrollback with searching and bookmarks.

### Verification

- Browser tests covered command saving, completion, simulated output, archive and viewing.

## [0.0.4] - 2026-12-20

- Add unauthenticated HTTP CONNECT and SOCKS5 proxy support for SSH, SFTP and tunnels. Add optional Windows credential entry and DPAPI password protection.

### Verification

- Windows OpenSSH invoked the compiled helper. Negotiation and SSH banner boundaries were checked. Native credential dialogs remained a manual check.

## [0.0.3] - 2026-12-20

- Introduce SFTP panels, uploads, downloads, directory operations, rename, permissions, deletion and UTF-8 editing. Reject overwrite and require original-text checks and POSIX replacement.

### Verification

- Eight Rust tests passed. Loopback and browser fixtures checked transfer and editing behavior. Interactive password prompts required manual testing.

## [0.0.2] - 2026-12-20

- Launch the Windows desktop with an offline WebView2 interface, six palettes, hosts, groups, identities, key generation, configuration import, tabs, splits, workspaces, broadcast, snippets and forwarding. Password persistence is off by default.

### Verification

- Isolated WebView2 startup and interface checks ran. SFTP panels arrived later.

## [0.0.1] - 2026-12-20

- Start the Rust Windows core from 0.0.0. Add ConPTY sessions, input and resize, SSH options, jump chains, keys, certificates, agent and X11 forwarding, keepalives, environment, startup commands and local DPAPI protection.

### Verification

- Six library tests passed. No desktop entry, real serial device or external server was used.
