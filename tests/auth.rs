#![cfg(windows)]
//! Run the built GUI executable as OpenSSH's actual pipe helper.
use anyhow::{Context, Result, ensure};
use spacelibre_termius::connection::{Host, ssh};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    process::{Command, Stdio},
    thread,
};
const EXE: &str = env!("CARGO_BIN_EXE_spacelibre-termius");

#[test]
#[ignore = "requires python with paramiko and Windows OpenSSH"]
fn password_and_proxy() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let mut server = Command::new("python")
        .arg("tests/ssh_fixture.py")
        .arg(temp.path())
        .arg("auth")
        .stdout(Stdio::piped())
        .spawn()?;
    let result = (|| -> Result<()> {
        let mut lines = BufReader::new(server.stdout.take().unwrap()).lines();
        let port = lines.next().context("fixture stopped")??.parse()?;
        let password = lines.next().context("missing fixture credential")??;
        let mut h = Host {
            address: "127.0.0.1".into(),
            user: "test".into(),
            startup: "echo ready".into(),
            port,
            ..Host::default()
        };
        h.credential = h.seal(&password)?;
        let helper = temp.path().join("fixture-prompt.exe");
        let event = temp.path().join("prompted");
        ensure!(
            Command::new("rustc")
                .arg("tests/support/fixture_prompt.rs")
                .arg("-o")
                .arg(&helper)
                .status()?
                .success()
        );
        let known = std::fs::read_to_string(temp.path().join("known"))?;
        let expected = &spacelibre_termius::known::records(&known)[0].fingerprint;
        let first_contact = |file: &str, fingerprint: &str| -> Result<_> {
            Ok(Command::new(ssh("ssh.exe"))
                .current_dir(temp.path())
                .args([
                    "-F",
                    "NUL",
                    "-o",
                    "GlobalKnownHostsFile=NUL",
                    "-o",
                    &format!("UserKnownHostsFile={file}"),
                ])
                .args(h.args("ssh", None)?)
                .envs(h.helper_env()?)
                .env("SSH_ASKPASS", &helper)
                .env("FIXTURE_APP", EXE)
                .env("FIXTURE_EVENT", &event)
                .env("FIXTURE_FINGERPRINT", fingerprint)
                .stdin(Stdio::null())
                .output()?)
        };
        let declined = first_contact("fresh", "decline")?;
        ensure!(
            !declined.status.success() && event.exists(),
            "missing host confirmation: {}",
            String::from_utf8_lossy(&declined.stderr)
        );
        ensure!(!temp.path().join("fresh").exists());
        std::fs::remove_file(&event)?;
        let accepted = first_contact("fresh", expected)?;
        ensure!(
            accepted.status.success() && event.exists(),
            "{}",
            String::from_utf8_lossy(&accepted.stderr)
        );
        std::fs::remove_file(&event)?;
        ensure!(first_contact("fresh", "decline")?.status.success() && !event.exists());
        let replaced = first_contact("changed", expected)?;
        ensure!(!replaced.status.success() && !event.exists());
        ensure!(
            String::from_utf8_lossy(&replaced.stderr)
                .contains("REMOTE HOST IDENTIFICATION HAS CHANGED")
        );
        let mut changed = h.clone();
        changed.user = "different".into();
        assert!(changed.args("ssh", None).is_err());
        changed = h.clone();
        changed.port = 22;
        assert!(changed.args("ssh", None).is_err());
        let auth = |host: &Host| -> Result<()> {
            let args = host
                .args("ssh", None)?
                .into_iter()
                .map(|s| {
                    s.replace(
                        &std::env::current_exe()
                            .unwrap()
                            .to_string_lossy()
                            .replace('\\', "/"),
                        &EXE.replace('\\', "/"),
                    )
                })
                .collect::<Vec<_>>();
            assert!(!args.join(" ").contains(&password));
            let output = Command::new(ssh("ssh.exe"))
                .current_dir(temp.path())
                .args([
                    "-F",
                    "NUL",
                    "-o",
                    "UserKnownHostsFile=known",
                    "-o",
                    "GlobalKnownHostsFile=NUL",
                ])
                .args(args)
                .envs(host.helper_env()?)
                .env("SSH_ASKPASS", EXE)
                .stdin(Stdio::null())
                .output()?;
            ensure!(
                output.status.success()
                    && String::from_utf8_lossy(&output.stdout).contains("loopback ready"),
                "{}: {}",
                host.proxy_type,
                String::from_utf8_lossy(&output.stderr)
            );
            Ok(())
        };
        auth(&h)?;
        for scheme in ["http", "socks5"] {
            let proxy = TcpListener::bind("127.0.0.1:0")?;
            h.proxy_type = scheme.into();
            h.proxy_host = h.address.clone();
            h.proxy_port = proxy.local_addr()?.port();
            thread::spawn(move || -> std::io::Result<()> {
                let (mut client, _) = proxy.accept()?;
                let mut reader = BufReader::new(client.try_clone()?);
                if scheme == "socks5" {
                    let mut greeting = [0; 3];
                    reader.read_exact(&mut greeting)?;
                    assert_eq!(greeting, [5, 1, 0]);
                    client.write_all(&[5, 0])?;
                    let mut request = [0; 10];
                    reader.read_exact(&mut request)?;
                    let [high, low] = port.to_be_bytes();
                    assert_eq!(request, [5, 1, 0, 1, 127, 0, 0, 1, high, low]);
                } else {
                    let mut request = String::new();
                    while !request.ends_with("\r\n\r\n") && request.len() < 4096 {
                        if reader.read_line(&mut request)? == 0 {
                            return Ok(());
                        }
                    }
                    assert!(request.starts_with(&format!("CONNECT 127.0.0.1:{port} ")));
                }
                let mut upstream = TcpStream::connect(("127.0.0.1", port))?;
                if scheme == "socks5" {
                    let [high, low] = upstream.local_addr()?.port().to_be_bytes();
                    client.write_all(&[5, 0, 0, 1, 127, 0, 0, 1, high, low])?;
                } else {
                    client.write_all(b"HTTP/1.1 200 OK\r\n\r\n")?;
                }
                let mut writer = upstream.try_clone()?;
                thread::spawn(move || {
                    let _ = std::io::copy(&mut reader, &mut writer);
                });
                std::io::copy(&mut upstream, &mut client)?;
                Ok(())
            });
            auth(&h)?;
        }
        Ok(())
    })();
    let _ = server.kill();
    let _ = server.wait();
    result
}
