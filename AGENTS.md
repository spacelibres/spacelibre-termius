# spacelibre SSH repository rules

**English** · [简体中文](AGENTS.zh-CN.md) · [Wiki](https://github.com/spacelibres/spacelibre-termius/wiki) · [Downloads](https://github.com/spacelibres/spacelibre-termius/releases/latest)

Apply these rules to every commit. Check the Git status, version, relevant implementation, tests and documentation first. Preserve unrelated uncommitted work.

## Implementation language

Write new code in Rust. Limit non-Rust application code to browser bindings and rendering required by the WASM client. Keep the desktop engine, SSH, SFTP, account administration, MCP, webhook, deployment logic and updater in Rust. Existing WebView, mobile launcher, test and build files are migration work. Do not expand them into new services or package an interpreter. Review changes inside existing files as well as the source policy check. See the [maintenance guide](docs/maintenance.md).

## Mandatory build cleanup

- Finish every build and test cycle by cleaning its temporary files. Keep one latest successful build per deliverable. After successful publication keep only the newest local package set. Preserve the last working product if the replacement fails.
- Run `npm run clean:build` after direct Cargo commands and after a failed or interrupted build. Remove any temporary test binaries, scratch targets and package copies you created. Check the output directories before reporting completion. If a build holds a lock, wait and repeat the cleanup.
- Only clean verified project outputs. Never follow links or delete user data, installed rollback files, shared Cargo caches or another project's files. See [build storage](docs/maintenance.md#build-storage).

## Before each commit

1. Document actual behavior, configuration, arguments, limits and tests for every affected module using the [maintenance guide](docs/maintenance.md). Keep English as the default and update the matching `.zh-CN.md` version. Updating only the patch, generated references or changelogs is insufficient.
2. Each verified milestone is one commit and one patch increment. Keep both Cargo manifests and locks, npm manifest and lock synchronized. Prepend exactly one version to [CHANGELOG.md](CHANGELOG.md) and [CHANGELOG.zh-CN.md](CHANGELOG.zh-CN.md) using Beijing time. List concrete changes and results, failures and untested cases under `### Verification` and `### 验证` respectively. Keep old entries intact.
3. Run `npm run docs:sync`, review both references and run focused tests and `npm run test:docs`. On Windows use `./scripts/verify.ps1 -Release -Pending` for full verification. Never report skipped or failed checks as passing.
4. Stage the relevant source, tests, documents and versions by path. Run `git diff --cached --check` and `npm run docs:staged`. Read the staged diff. Address failures directly. Preserve hooks and avoid unrelated documentation edits that only satisfy checks.
5. Create an annotated version tag after committing. Run `node scripts/history.mjs` and `npm run docs:history`. Push the commit and tag atomically when authorized. Never rewrite published history. Verify source tags and downloadable releases separately. With release authorization follow the [update guide](docs/updates.md) on the signing host, then verify Latest, the release event and an older client's upgrade. A tag or build alone cannot deliver an update.

## Product and releases

- Apply the spacelibre VI skill and [versioned source](https://github.com/spacelibres/vi) to visual work. Use the official SVG, complete palette roles, continuous orbital composition, approved fonts and output checks. The full-color planet follows the auxiliary palette. Monochrome black, white and navy marks keep the planet, orbit and entire wordmark in one original ink.
- Localize new UI text across 22 languages and 23 locales, including RTL checks. Record which platform behaviors apply to the desktop, gateway, browser and mobile.
- Preserve SSH host verification, update signature verification and Windows publisher checks. Exclude secrets, tokens, user data, build directories and installation binaries from commits. Follow [Windows signing](docs/windows-signing.md) and [updates](docs/updates.md). Record unverified platforms and external services accurately.
