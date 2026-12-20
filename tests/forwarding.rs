#![cfg(windows)]
//! Exercise the actual Windows OpenSSH process against a disposable server.
//! Every listener is 127.0.0.1 and the server accepts one fixed exchange.
use anyhow::{Context, Result, ensure};
use spacelibre_termius::connection::{Forward, Host, ssh};
use std::{process::Stdio, time::Duration};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::{TcpListener, TcpStream},
    process::Command,
    time::{sleep, timeout},
};

#[tokio::test]
#[ignore = "requires python with paramiko and Windows OpenSSH"]
async fn forwarding_traffic() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let target = TcpListener::bind(("127.0.0.1", 0)).await?;
    let destination = target.local_addr()?.port();
    let remote = TcpListener::bind(("127.0.0.1", 0)).await?;
    let remote_port = remote.local_addr()?.port();
    let mut fixture = Command::new("python")
        .arg("tests/ssh_fixture.py")
        .arg(temp.path())
        .arg("forward")
        .arg(destination.to_string())
        .arg(remote_port.to_string())
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()?;
    let mut lines = BufReader::new(fixture.stdout.take().unwrap()).lines();
    let port = timeout(Duration::from_secs(15), lines.next_line())
        .await??
        .context("no SSH listener")?
        .parse()?;
    let host = Host {
        user: "test".into(),
        address: "127.0.0.1".into(),
        port,
        key: temp.path().join("identity").to_string_lossy().into_owned(),
        ..Host::default()
    };
    let mut reserved = Some(remote);
    for mode in ["local", "dynamic", "remote"] {
        let slot = match reserved.take_if(|_| mode == "remote") {
            Some(socket) => socket,
            None => TcpListener::bind(("127.0.0.1", 0)).await?,
        };
        let listen = slot.local_addr()?.port();
        let rule = Forward {
            mode: mode.into(),
            listen,
            target: host.address.clone(),
            destination,
        };
        drop(slot);
        let mut client = Command::new(ssh("ssh.exe"))
            .current_dir(temp.path())
            .args([
                "-F",
                "NUL",
                "-o",
                "BatchMode=yes",
                "-o",
                "UserKnownHostsFile=known",
                "-o",
                "GlobalKnownHostsFile=NUL",
            ])
            .args(host.args("forward", Some(&rule))?)
            .stdin(Stdio::null())
            .kill_on_drop(true)
            .spawn()?;
        let exchange = async {
            let mut sender = loop {
                if let Some(status) = client.try_wait()? {
                    anyhow::bail!("ssh exited with {status}");
                }
                if let Ok(socket) = TcpStream::connect(("127.0.0.1", listen)).await {
                    break socket;
                }
                sleep(Duration::from_millis(40)).await;
            };
            if mode == "dynamic" {
                sender.write_all(&[5, 1, 0]).await?;
                let mut response = [0; 2];
                sender.read_exact(&mut response).await?;
                ensure!(response == [5, 0], "SOCKS negotiation failed");
                let [high, low] = destination.to_be_bytes();
                sender
                    .write_all(&[5, 1, 0, 1, 127, 0, 0, 1, high, low])
                    .await?;
                let mut response = [0; 10];
                sender.read_exact(&mut response).await?;
                ensure!(response[..4] == [5, 0, 0, 1], "SOCKS connection failed");
            }
            sender.write_all(b"ping").await?;
            let (mut sink, peer) = target.accept().await?;
            ensure!(peer.ip().is_loopback());
            let mut data = [0; 4];
            sink.read_exact(&mut data).await?;
            ensure!(&data == b"ping");
            sink.write_all(b"pong").await?;
            sender.read_exact(&mut data).await?;
            ensure!(&data == b"pong");
            Ok::<(), anyhow::Error>(())
        };
        timeout(Duration::from_secs(12), exchange)
            .await
            .with_context(|| format!("{mode} timed out"))?
            .with_context(|| format!("{mode} failed"))?;
        client.kill().await?;
    }
    fixture.kill().await?;
    Ok(())
}
