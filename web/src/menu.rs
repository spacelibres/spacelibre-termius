//! Local administration only, never reached through the WebSocket.
use anyhow::{Context, Result, ensure};
use std::{
    io::{self, Write},
    path::PathBuf,
};
fn ask(label: &str) -> Result<String> {
    print!("{label} > ");
    io::stdout().flush()?;
    let mut line = String::new();
    ensure!(io::stdin().read_line(&mut line)? > 0, "Input closed");
    Ok(line.trim().into())
}
pub fn run() -> Result<Vec<String>> {
    #[cfg(windows)]
    let base = PathBuf::from(std::env::var_os("LOCALAPPDATA").context("LOCALAPPDATA")?);
    #[cfg(unix)]
    let base = PathBuf::from(std::env::var_os("HOME").context("HOME")?).join(".local/share");
    let dir = base.join("spacelibre/gateway");
    let mut create = std::fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        create.mode(0o700);
    }
    create.recursive(true).create(&dir)?;
    println!(
        "spacelibre SSH Web · v{}\n{}",
        env!("CARGO_PKG_VERSION"),
        dir.display()
    );
    loop {
        println!(
            "\n1  新增账号 / Add account\n2  授权主机 / Grant host\n3  启动服务 / Start http://127.0.0.1:8787\n4  撤销主机 / Revoke host\n5  更新令牌 / Rotate token\n6  停用账号 / Disable account\n7  列出账号和主机 / List accounts and hosts\n8  团队权限 / Team permissions\n9  启用动态口令 / Enable TOTP\n10 停用动态口令 / Disable TOTP\n11 审计记录 / Audit\n0  退出 / Quit"
        );
        let command = match ask("选择 / Select")?.as_str() {
            "1" => "add-user",
            "2" => "grant",
            "3" => return Ok(vec!["serve".into(), dir.to_string_lossy().to_string()]),
            "4" => "revoke",
            "5" => "rotate",
            "6" => "disable",
            "0" => std::process::exit(0),
            "8" => "team",
            "9" => "totp-enable",
            "10" => "totp-disable",
            "11" => {
                if let Err(e) = crate::api::export(&dir, "audit", &[]) {
                    println!("{e}")
                }
                continue;
            }
            "7" => {
                for f in std::fs::read_dir(&dir)? {
                    let file = f?.file_name();
                    if let Some(account) = file
                        .to_str()
                        .and_then(|s| s.strip_prefix("account-"))
                        .and_then(|s| s.strip_suffix(".json"))
                        && let Ok(info) = crate::accounts::read(&dir, account)
                    {
                        println!("{account}  {:?}", info.teams);
                        for t in info.targets {
                            println!(
                                "    {}  {}  {}@{}:{}",
                                t.id, t.name, t.user, t.address, t.port
                            )
                        }
                    }
                }
                continue;
            }
            _ => continue,
        };
        let mut params = vec![ask("账号 / Account (a-z 0-9 _ -)")?];
        if command == "team" {
            params.push(ask("团队标识 / Team ID")?);
            params.push(ask("权限 / read, write, remove")?);
        }
        if command == "totp-enable" {
            println!(
                "请在私密终端保存验证器配置。/ Import this private URI into your authenticator."
            )
        }
        if matches!(command, "grant" | "revoke") {
            params.push(ask("主机标识 / Host ID")?)
        }
        if command == "grant" {
            for field in [
                "名称 / Label",
                "地址 / Address",
                "端口 / Port (22)",
                "SSH 用户 / SSH user",
            ] {
                let mut value = ask(field)?;
                if field.contains("(22)") && value.is_empty() {
                    value = "22".into()
                }
                params.push(value);
            }
        }
        if matches!(command, "rotate" | "disable" | "totp-disable")
            && ask("确认 / Type YES")? != "YES"
        {
            continue;
        }
        if command == "rotate" || command == "add-user" {
            println!("访问令牌仅显示一次，请妥善保存。/ Save the token now. It is shown once.")
        }
        if let Err(e) = crate::accounts::change(&dir, command, &params) {
            println!("{e:#}")
        } else {
            println!("OK")
        }
    }
}
