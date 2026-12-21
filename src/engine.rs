//! Fixed system OpenSSH. Never evaluate a user's Match exec during diagnostics.
use anyhow::{Result, ensure};
use serde_json::{Value, json};
use std::{
    path::PathBuf,
    process::{Command, Stdio},
};

pub fn program() -> PathBuf {
    #[cfg(windows)]
    return PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into()))
        .join("System32")
        .join("OpenSSH")
        .join("ssh.exe");
    #[cfg(unix)]
    PathBuf::from("/usr/bin/ssh")
}

fn query(args: &[&str]) -> Result<String> {
    let mut cmd = Command::new(program());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let out = cmd.args(args).stdin(Stdio::null()).output()?;
    ensure!(out.status.success(), "OpenSSH query failed");
    let bytes = if out.stdout.is_empty() {
        out.stderr
    } else {
        out.stdout
    };
    Ok(String::from_utf8(bytes)?.trim().to_owned())
}

pub fn report() -> Result<Value> {
    let mut info = json!({"path":program(),"version":query(&["-V"])?,"supported":{},"defaults":{}});
    for group in ["kex", "cipher", "mac", "key", "sig"] {
        info["supported"][group] = query(&["-Q", group])
            .map(|s| json!(s.lines().collect::<Vec<_>>()))
            .unwrap_or(Value::Null);
    }
    let null = if cfg!(windows) { "NUL" } else { "/dev/null" };
    if let Ok(config) = query(&["-G", "-F", null, "diagnostic.invalid"]) {
        for line in config.lines() {
            if let Some((k, v)) = line.split_once(' ')
                && matches!(
                    k,
                    "kexalgorithms"
                        | "hostkeyalgorithms"
                        | "pubkeyacceptedalgorithms"
                        | "ciphers"
                        | "macs"
                )
            {
                info["defaults"][k] = json!(v.trim().split(',').collect::<Vec<_>>());
            }
        }
    }
    Ok(info)
}

#[cfg(test)]
#[test]
fn reports_no_account_configuration() {
    let r = report().unwrap();
    assert!(r["version"].as_str().unwrap().contains("OpenSSH"));
    assert!(r["supported"]["kex"].is_array());
    assert!(r["defaults"]["ciphers"].is_array());
    assert!(r["defaults"].get("user").is_none());
}
