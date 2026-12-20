use crate::i18n::tr;
use anyhow::{Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
use std::path::PathBuf;

#[derive(Clone, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Host {
    pub address: String,
    pub port: u16,
    pub user: String,
    pub key: String,
    pub cert: String,
    pub jump: String,
    pub agent: bool,
    pub x11: bool,
    pub env: String,
    pub keep_alive: u16,
    pub startup: String,
    pub baud: u32,
    pub proxy_type: String,
    pub proxy_host: String,
    pub proxy_port: u16,
    pub credential: String,
}

#[derive(Clone, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Forward {
    pub mode: String,
    pub listen: u16,
    pub target: String,
    pub destination: u16,
}

pub const HOME: &str = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
#[cfg(windows)]
pub fn system(name: &str) -> PathBuf {
    PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into()))
        .join("System32")
        .join(name)
}

pub fn ssh(program: &str) -> PathBuf {
    #[cfg(windows)]
    {
        system("OpenSSH").join(program)
    }
    #[cfg(unix)]
    {
        PathBuf::from("/usr/bin").join(program.trim_end_matches(".exe"))
    }
}

fn token(value: &str, extra: &str) -> bool {
    !value.is_empty()
        && !value.starts_with('-')
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c) || extra.contains(c))
}

pub fn check_address(value: &str) -> Result<()> {
    ensure!(
        token(value, "") || value.parse::<std::net::Ipv6Addr>().is_ok(),
        tr("Enter a domain, IPv4 or IPv6 address.")
    );
    Ok(())
}

fn check_hop(hop: &str) -> Result<()> {
    let mut addr = hop;
    if let Some((user, dest)) = hop.split_once('@') {
        ensure!(token(user, ""), tr("Invalid jump host username"));
        addr = dest;
    }
    let (domain, rest) = if let Some(v) = addr.strip_prefix('[') {
        v.split_once(']')
            .ok_or_else(|| anyhow::anyhow!(tr("Invalid jump host IPv6 address")))?
    } else {
        addr.split_at(addr.find(':').unwrap_or(addr.len()))
    };
    check_address(domain)?;
    if !rest.is_empty() {
        ensure!(
            rest.strip_prefix(':')
                .and_then(|p| p.parse::<u16>().ok())
                .is_some_and(|p| p > 0),
            tr("Invalid jump host port")
        );
    }
    Ok(())
}

impl Host {
    pub fn seal(&self, secret: &str) -> Result<String> {
        self.validate()?;
        ensure!(
            !self.user.is_empty() && !secret.is_empty() && self.jump.is_empty(),
            tr("Saving a password requires a direct connection and a username.")
        );
        let bytes = serde_json::to_vec(&(&self.address, self.port, &self.user, secret))?;
        Ok(STANDARD.encode(crate::vault::protect(&bytes, true)?))
    }
    pub fn unseal(code: &str) -> Result<(String, u16, String, String)> {
        Ok(serde_json::from_slice(&crate::vault::protect(
            &STANDARD.decode(code)?,
            false,
        )?)?)
    }
    pub fn helper_env(&self) -> Result<Vec<(&'static str, std::ffi::OsString)>> {
        Ok(vec![
            ("SSH_ASKPASS_REQUIRE", "force".into()),
            ("SSH_ASKPASS", std::env::current_exe()?.into_os_string()),
            ("SPACELIBRE_ASKPASS", "1".into()),
            ("SPACELIBRE_LANGUAGE", crate::i18n::current().into()),
            ("SPACELIBRE_CREDENTIAL", self.credential.clone().into()),
        ])
    }
    pub fn validate(&self) -> Result<()> {
        check_address(&self.address)?;
        ensure!(self.port > 0, tr("Enter a valid port."));
        ensure!(
            self.user.is_empty() || token(&self.user, "\\@+"),
            tr("Invalid username")
        );
        for path in [&self.key, &self.cert] {
            ensure!(
                !path.contains(['\r', '\n', '"', '\0', '%']),
                tr("Invalid key file path")
            );
        }
        if !self.jump.is_empty() {
            ensure!(
                self.proxy_type.is_empty() && self.credential.is_empty(),
                tr("Jump hosts cannot be combined with a proxy or automatic password login.")
            );
            for hop in self.jump.split(',') {
                check_hop(hop)?;
            }
        }
        Ok(())
    }

    pub fn args(&self, kind: &str, rule: Option<&Forward>) -> Result<Vec<String>> {
        self.validate()?;
        let mut args = vec![
            "-o".into(),
            "StrictHostKeyChecking=ask".into(),
            "-o".into(),
            "ConnectTimeout=20".into(),
            "-o".into(),
            format!("ServerAliveInterval={}", self.keep_alive),
            "-p".into(),
            self.port.to_string(),
        ];
        if !self.credential.is_empty() {
            let (address, port, user, _) = Self::unseal(&self.credential)?;
            ensure!(
                address == self.address && port == self.port && user == self.user,
                tr("The destination changed. Remove or save the password again.")
            );
            // Keep "ask": OpenSSH must confirm a new key before requesting the
            // saved password. A changed key is still rejected by OpenSSH.
            args.extend([
                "-o".into(),
                "PreferredAuthentications=password".into(),
                "-o".into(),
                "NumberOfPasswordPrompts=1".into(),
            ]);
        }
        if !self.proxy_type.is_empty() {
            let command = crate::proxy::command(
                &self.proxy_type,
                &self.proxy_host,
                self.proxy_port,
                &self.address,
                self.port,
            )?;
            args.extend(["-o".into(), command]);
        }
        if !self.user.is_empty() {
            args.extend(["-l".into(), self.user.clone()]);
        }
        if !self.key.is_empty() {
            args.extend([
                "-o".into(),
                "IdentitiesOnly=yes".into(),
                "-i".into(),
                self.key.clone(),
            ]);
        }
        if !self.cert.is_empty() {
            args.extend([
                "-o".into(),
                format!("CertificateFile=\"{}\"", self.cert.replace('\\', "/")),
            ]);
        }
        if !self.jump.is_empty() {
            args.extend(["-J".into(), self.jump.clone()]);
        }
        match kind {
            "ssh" => {
                if self.agent {
                    args.push("-A".into());
                }
                if self.x11 {
                    args.push("-X".into());
                }
                for line in self.env.lines().filter(|s| !s.is_empty()) {
                    let Some((name, value)) = line.split_once('=') else {
                        bail!(tr("Use NAME=value for environment variables."))
                    };
                    ensure!(
                        token(name, "") && !value.contains(['"', '\n', '\r', '\\']),
                        tr("Invalid environment variable")
                    );
                    args.extend(["-o".into(), format!("SetEnv={name}=\"{value}\"")]);
                }
                args.push("-tt".into());
            }
            "sftp" => args.extend(["-T".into(), "-s".into()]),
            "forward" => {
                let Some(f) = rule else {
                    bail!(tr("Missing forwarding rule"))
                };
                ensure!(f.listen > 0, tr("Invalid listening port"));
                args.extend(["-N".into(), "-o".into(), "ExitOnForwardFailure=yes".into()]);
                let binding = format!("127.0.0.1:{}", f.listen);
                match f.mode.as_str() {
                    "dynamic" => args.extend(["-D".into(), binding]),
                    "local" | "remote" => {
                        check_address(&f.target)?;
                        ensure!(f.destination > 0, tr("Invalid destination port"));
                        let dest = if f.target.contains(':') {
                            format!("[{}]", f.target)
                        } else {
                            f.target.clone()
                        };
                        args.extend([
                            if f.mode == "local" { "-L" } else { "-R" }.into(),
                            format!("{binding}:{dest}:{}", f.destination),
                        ]);
                    }
                    _ => bail!(tr("Unknown forwarding type")),
                }
            }
            _ => bail!(tr("Unknown session type")),
        }
        args.push(self.address.clone());
        if kind == "sftp" {
            args.push("sftp".into());
        }
        if kind == "ssh" && !self.startup.is_empty() {
            // OpenSSH runs this explicitly selected command only after authentication.
            args.push(format!("{}\nexec \"$SHELL\" -l", self.startup));
        }
        Ok(args)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn test_host() -> Host {
        Host {
            address: "::1".into(),
            port: 2202,
            user: "alice".into(),
            ..Default::default()
        }
    }
    #[test]
    fn reject_options_and_shell_syntax() {
        for addr in [
            "-V",
            "-oProxyCommand=calc",
            "foo bar",
            "foo|bar",
            "$(x)",
            "a\nb",
            "",
        ] {
            assert!(
                Host {
                    address: addr.into(),
                    ..test_host()
                }
                .args("ssh", None)
                .is_err()
            );
        }
        for jump in ["-Fbad", "a@-oBad", "a:99999", "foo,;bad", "host:0"] {
            assert!(
                Host {
                    jump: jump.into(),
                    ..test_host()
                }
                .validate()
                .is_err()
            );
        }
    }
    #[test]
    fn chain_and_subsystem() {
        let h = Host {
            jump: "root@box:2022,[::1]:22".into(),
            startup: "echo ready".into(),
            agent: true,
            ..test_host()
        };
        let args = h.args("sftp", None).unwrap();
        assert!(args.ends_with(&["-s".into(), "::1".into(), "sftp".into()]));
        assert!(!args.contains(&"-A".into()));
        assert!(
            h.args("ssh", None)
                .unwrap()
                .last()
                .unwrap()
                .starts_with("echo ready")
        );
    }
    #[test]
    fn forward_loopback_only() {
        for (mode, flag) in [("remote", "-R"), ("local", "-L"), ("dynamic", "-D")] {
            let rule = Forward {
                mode: mode.into(),
                listen: 1080,
                target: "::1".into(),
                destination: 80,
            };
            let args = test_host().args("forward", Some(&rule)).unwrap();
            assert!(args.contains(&flag.to_owned()));
            assert!(args.iter().any(|x| x.starts_with("127.0.0.1:1080")));
        }
    }
}
