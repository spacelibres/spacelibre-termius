//! Run against the Git index in both the commit hook and full-history CI.
//! Compare to the last release before the Rust-only rule. No build dependencies.
use std::process::Command;

fn git(args: &[&str]) -> String {
    let output = Command::new("git").args(args).output().expect("Git");
    assert!(output.status.success(), "Cannot read the staged Git index.");
    String::from_utf8(output.stdout).expect("UTF-8 paths")
}

fn allowed(path: &str) -> bool {
    if path.starts_with("deploy/") {
        return matches!(
            path,
            "deploy/slssh.service"
                | "deploy/slssh-mirror.service"
                | "deploy/slssh-webhook.service"
                | "deploy/termius.caddy"
        );
    }
    if path.starts_with("web/")
        && !path.starts_with("web/src/")
        && (path.ends_with(".ts") || path.ends_with(".tsx"))
    {
        return true;
    }
    matches!(
        path.rsplit_once('.').map(|(_, ext)| ext),
        Some(
            "rs" | "md"
                | "txt"
                | "toml"
                | "lock"
                | "json"
                | "css"
                | "svg"
                | "gitignore"
                | "gitattributes"
        )
    )
}

fn main() {
    // Existing v0.0.43 paths only. Remove entries when their Rust replacement lands.
    const LEGACY: &[&str] = &[
        ".githooks/pre-commit",
        ".githooks/pre-push",
        ".github/workflows/desktop.yml",
        ".github/workflows/docs.yml",
        ".github/workflows/integration.yml",
        ".github/workflows/update.yml",
        "index.html",
        "mobile/android/AndroidManifest.xml",
        "mobile/android/MainActivity.java",
        "mobile/android/build.sh",
        "mobile/android/smoke.sh",
        "mobile/ios/Main.swift",
        "mobile/ios/build.sh",
        "mobile/launcher.html",
        "mobile/prepare.mjs",
        "packaging/linux.sh",
        "packaging/macos.sh",
        "packaging/spacelibre-termius.desktop",
        "packaging/windows.nsi",
        "scripts/brand.mjs",
        "scripts/build-updates.mjs",
        "scripts/check-runtime.ps1",
        "scripts/docs.mjs",
        "scripts/history.mjs",
        "scripts/icon.mjs",
        "scripts/install-hooks.mjs",
        "scripts/installer.ps1",
        "scripts/notices.mjs",
        "scripts/publish-update.mjs",
        "scripts/release-update.mjs",
        "scripts/update-artifact.mjs",
        "scripts/update-key.mjs",
        "scripts/verify.ps1",
        "scripts/version.mjs",
        "scripts/windows-sign.ps1",
        "tests/desktop.js",
        "tests/docs.mjs",
        "tests/locales.mjs",
        "tests/mcp.mjs",
        "tests/mobile-https.mjs",
        "tests/mobile.mjs",
        "tests/portal.mjs",
        "tests/profiles.mjs",
        "tests/ssh_fixture.py",
        "tests/ui.mjs",
        "tests/update-channel.mjs",
        "tests/web.mjs",
        "tests/windows-signing.ps1",
        "ui/bridge.ts",
        "ui/controls.tsx",
        "ui/divider.tsx",
        "ui/edit.tsx",
        "ui/files.tsx",
        "ui/i18n.ts",
        "ui/journal.tsx",
        "ui/main.tsx",
        "ui/model.ts",
        "ui/terminal.tsx",
        "ui/theme.ts",
        "ui/updates.tsx",
        "vite.config.ts",
        "web/icons.mjs",
        "web/index.html",
    ];
    let index = git(&["ls-files", "-z"]);
    let mut invalid = false;
    for path in index.split_terminator('\0') {
        if allowed(path) {
            continue;
        }
        if LEGACY.contains(&path) {
            continue;
        }
        eprintln!("Use Rust for new code outside the WASM interface: {path}");
        invalid = true;
    }
    for (unit, action) in [
        ("slssh", "serve-managed"),
        ("slssh-webhook", "release-hook"),
        ("slssh-mirror", "mirror-watch"),
    ] {
        let body = git(&["show", &format!(":deploy/{unit}.service")]);
        let commands = body
            .lines()
            .map(str::trim)
            .filter(|l| l.starts_with("Exec"))
            .collect::<Vec<_>>();
        let expected = format!("ExecStart=/opt/slssh/spacelibre-gateway {action}");
        assert!(
            commands.len() == 1
                && (commands[0] == expected || commands[0].starts_with(&format!("{expected} "))),
            "Use the Rust gateway directly in {unit}"
        );
    }
    assert!(!invalid, "Rust source policy failed");
    println!("Rust source and systemd entry point checks passed.");
}

#[test]
fn boundaries() {
    for good in [
        "web/src/service.rs",
        "tests/fixture.rs",
        "scripts/verify.rs",
        "web/bind.ts",
        "docs/example.md",
    ] {
        assert!(allowed(good));
    }
    for bad in [
        "deploy/serve.py",
        "deploy/run.sh",
        "web/src/bridge.ts",
        "ui/helper.ts",
        "src/a.cpp",
        "mobile/other.java",
        "scripts/other.mjs",
        "tests/extra.py",
    ] {
        assert!(!allowed(bad));
    }
}
