# Contributor and release guide

**English** · [简体中文](maintenance.zh-CN.md) · [Wiki](https://github.com/spacelibres/spacelibre-termius/wiki) · [Downloads](https://github.com/spacelibres/spacelibre-termius/releases/latest)

Check `git status -sb` and `node scripts/version.mjs` before work. Each small, verified milestone gets a single commit, patch increment and annotated tag. Follow the [repository rules](../AGENTS.md).

## Rust source policy

The commit hook compiles the staged `scripts/rust-policy.rs` with rustc. CI repeats the index check and tests its rules. The finite list of existing files comes from `v0.0.43`. Remove entries when replacing those files. New source files must use Rust except TypeScript and TSX for browser-side WASM integration under web/ outside web/src/. The gateway, release receiver and mirror each have a dedicated unit. Each service must invoke its designated Rust command directly. Keep configuration declarative. Test locally with `rustc --edition 2024 scripts/rust-policy.rs -o output/rust-policy.exe` and run that binary after staging.

The guard checks paths and systemd entry points. Review the actual code too. Pre-existing TypeScript and Preact for the desktop WebView, xterm.js, Java and Swift launchers, build and signing tools, Git hooks and test harnesses remain. Python and Paramiko only serve a disposable SSH/SFTP test fixture. No application service may depend on them. Move reusable logic into Rust when changing these areas.

## Build storage

Use current stable Cargo with [build.build-dir](https://doc.rust-lang.org/cargo/reference/config.html#buildbuild-dir). This checkout disables incremental compilation. Desktop intermediates live under `target/objects` and gateway and WASM intermediates under `web/target/objects`. Keep application data and manual files outside these Cargo directories.

Use `npm run desktop`, `npm run release`, `npm run gateway` or `npm run build:web`. The Rust wrapper runs the matching internal `:stage` script, then reclaims caches on success and on ordinary errors. Windows verification uses a final cleanup step even without `-Release`. Internal stages share dependencies within one cycle. Only run them inside a managed cycle.

For the default target, a successful desktop build selects the debug or release executable, removes the other copy, and discards generated dependency lists, symbol files and library intermediates. Desktop launch follows cleanup. The gateway and WASM are separate deliverables. A failed stage never selects a replacement. A new build must recompile dependencies.

After manual Cargo commands or a forced interruption, run `npm run clean:build`. For a successful direct desktop build, append `-- --debug` or `-- --verified` to select debug or release. Check the result and repeat after any busy profile becomes idle. Older layouts, links, external targets and custom caches require separate review. Remove scratch outputs you created.

Full verification runs Rust tests for desktop selection, locking, repeat cleanup, incomplete releases and file selection. Check the release executable, gateway, WASM and package hashes after cleanup. See [package retention](updates.md).

## Integration checks

Rust gateway tests include offline webhook checks. The browser suite covers disposable registration, MCP access, right-click clipboard actions and the public download catalog. Test the saved filename of each download, including when a server omits Content-Disposition. Check the portal links in light and dark themes. Verify fallback in an isolated cache with GitHub unavailable and verify every mirrored file against the signed manifest. Use Python 3.13 as on CI for the SSH fixture. The SFTP fixture normalizes its virtual POSIX paths independently of Windows drive semantics. Maintain the four bilingual skills under `skills/` with each relevant feature. Validate their SKILL.md frontmatter, linked guides and credential handling. Review site changes at desktop and mobile widths and test the live webhook separately.

The Windows job verifies the SHA-256 of the Windows x64 wasm-bindgen CLI archive before extraction. Update the pinned digest and version together. The SSH fixture allows up to 180 seconds between connections in CI. The Windows job installs the Chromium build matched to the locked Playwright version. To reproduce it, run `npx playwright install chromium`, set `CI=true` and `BROWSER_CHANNEL=chromium`, then run the UI and gateway suites. Hosted UI actions get 20 seconds and the gateway suite gets 180 seconds. Local defaults remain 4 seconds for desktop actions, 8 seconds for web actions and 80 seconds overall for web. Check prompt navigation after rendering and queue recovery after cancellation. Hold publication if integration fails, even if installers are available.

Main pushes and pull requests run the [integration workflow](../.github/workflows/integration.yml) with read-only repository permissions. Windows checks the UI, types, desktop Rust, loopback SSH/SFTP, WASM, gateway, MCP and browser workflows. RustSec and npm dependency checks also run weekly. Investigate unmaintained packages separately from known vulnerabilities. Linux selects the synchronous `dbus-secret-service` adapter directly through `dbus-secret-service-keyring-store`. Run `cargo tree --locked --target x86_64-unknown-linux-gnu -e features -i dbus-secret-service` and confirm `crypto-rust`. Audit both complete lockfiles, including unused optional branches. When changing the adapter, use an isolated D-Bus session and a disposable keyring to test reading a vault from the previous client, saving and reopening in both versions, and refusing to replace a missing key while the file exists.

Run `npm run test:web` after building the gateway. Its MCP fixture checks discovery, legacy initialization, pagination, environment filtering and disabled accounts. Local release checks include the offline and loopback tests. The two network-only tests report as ignored by default and are run explicitly against a published version as described in [Updates](updates.md).

## Documentation by module

| Changed area | Update both languages of at least one listed guide |
| --- | --- |
| Desktop Rust, UI, branding, locales and desktop tests | [Features](features.md) or [README](../README.md) |
| Gateway, browser, WASM and gateway tests | [Web](web.md) |
| Android, iOS, launchers and mobile tests | [Web](web.md) or [features](features.md) |
| Update engine, migration, update UI, release archives or publishing | [Updates](updates.md) |
| Windows packaging, runtime or signing | [Signing](windows-signing.md) or [README](../README.md) |
| Hooks, documentation checks, versioning or verification scripts | This guide or [rules](../AGENTS.md) |
| Dependencies, other packaging, builds or unmapped files | [README](../README.md) or this guide |

Pure patch substitutions in version files do not require dependency notes. Document entry points, defaults, examples, failure handling, platform limits and evidence. For a new command update Rust `USAGE`, dispatch, web documentation and tests. Extend the [mapping](../scripts/docs.mjs) for new directories. Keep the default English file and its `.zh-CN.md` counterpart together. The wiki uses the same sources.

## Setup

In a full clone, run `npm ci`. The prepare lifecycle sets local `core.hooksPath=.githooks`. With dependencies installed or scripts disabled, run `npm run prepare` explicitly. Check with `git config --local --get core.hooksPath`. If custom hooks exist, merge their behavior before initialization instead of replacing them.

## Commit sequence

1. Review the baseline, implement and run focused tests. Update the documents above in English and Chinese.
2. Prepend one `## [0.0.N] - YYYY-MM-DD` entry to each [changelog](../CHANGELOG.md), dated in Beijing. Increment the last component once. Include changes and a list of results and limits under `### Verification` in English and `### 验证` in Chinese. Preserve earlier entries.
3. From the root, build frontend resources before checking Rust and regenerate both [references](reference.md).

```sh
node scripts/version.mjs --bump
npm run build
cargo check
cargo check --manifest-path web/Cargo.toml
npm run docs:sync
npm run docs:check
npm run test:docs
```

4. Install the [test dependencies](../README.md#build-and-verify). Run `./scripts/verify.ps1 -Release -Pending` on Windows and `./scripts/installer.ps1 -Smoke` for packaging changes. Record actual outcomes. Ordinary test outputs go to `output/unsigned`.
5. Use `git add --` with explicit paths, `git diff --cached` and `npm run docs:staged`. Hooks check whitespace and the staged snapshot. Restage fixes before committing.
6. Use `v0.0.N description` as the subject and `git tag -a v0.0.N -m "release description"` on the same commit. Run `node scripts/history.mjs` and `npm run docs:history`. With authorization, push via `git push --atomic origin main --follow-tags`.

## Wiki publication

Run `npm run docs:wiki` to validate the working copy and render English and Chinese pages, sidebar and footer in `output/wiki-pages`. The command makes no network changes. For an authorized update, clone [the wiki](https://github.com/spacelibres/spacelibre-termius/wiki) from `https://github.com/spacelibres/spacelibre-termius.wiki.git` or fast-forward your existing wiki checkout. Compare generated pages with the current files, preserve independent edits, and commit the reviewed pages to the wiki repository. Use a normal push. Verify both home pages and their links after publication. The wiki is versioned separately from application code.

## Release verification

Check documentation and platform jobs. Run `node tests/update-channel.mjs` on Windows. With authorization and the original key use `npm run publish:update`. Confirm setup, portable ZIP, publisher status and SHA-256. See [signing](windows-signing.md) for the trusted publisher path and [updates](updates.md) for Latest, workflow, signed manifest, download, probe and restart checks. Record blockers and the last available version when publication fails.

## What checks cover

Checks compare versions, both changelogs, language links, generated references, commands, local links and headings, configuration variables, update interval and legacy version list. The staged comparison requires meaningful module documentation. Review behavior, wording and platform claims manually.

History checks follow first parents after v0.0.30 and use the full Git history and annotated tags. Check out the event SHA with `fetch-depth: 0` in CI to preserve the tag object. Older reference formats retain their version check. Do not run old scripts on a signing host. Compare tag object and commit with `git ls-remote`.
