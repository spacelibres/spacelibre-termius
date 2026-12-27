//! One browser navigation from a native Quick sign-in. Only a random, local
//! path goes through the OS URL handler. The password travels in a POST body.
use super::personal::fresh;
use anyhow::{Result, ensure};
use std::{
    io::{ErrorKind, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    thread,
    time::{Duration, Instant},
};

const SITE: &str = "https://termius.spacelibre.cn";
const LOCAL: Ipv4Addr = Ipv4Addr::LOCALHOST;

pub(super) struct Launch {
    listener: TcpListener,
    pub(super) port: u16,
    path: String,
}

impl Launch {
    pub(super) fn bind() -> Result<Self> {
        let listener = TcpListener::bind((LOCAL, 0))?;
        let port = listener.local_addr()?.port();
        ensure!(port >= 1024);
        listener.set_nonblocking(true)?;
        Ok(Self {
            listener,
            port,
            path: format!("/quick/{}", fresh()?),
        })
    }

    pub(super) fn start(self, password: &str, open: impl FnOnce(&str) -> Result<()>) -> Result<()> {
        ensure!(
            password.len() == 16
                && password
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        );
        let nonce = fresh()?;
        // No WebView-controlled markup or destination. Replace the transient history entry
        // and send only the loopback origin (needed to bind the POST to this port).
        let body = format!(
            r#"<!doctype html><meta charset="utf-8"><title>spacelibre SSH</title><form method="post" action="{SITE}/api/v1/quick/launch" autocomplete="off"><input type="hidden" name="password" value="{password}"></form><script nonce="{nonce}">history.replaceState(null,"","/");document.forms[0].submit()</script>"#
        );
        let page = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\
             Connection: close\r\nCache-Control: no-store\r\nReferrer-Policy: origin\r\n\
             X-Content-Type-Options: nosniff\r\nCross-Origin-Opener-Policy: same-origin\r\n\
             Content-Security-Policy: default-src 'none'; script-src 'nonce-{nonce}'; form-action {SITE}; base-uri 'none'; frame-ancestors 'none'\r\n\r\n{body}",
            body.len()
        );
        open(&format!("http://{LOCAL}:{}{}", self.port, self.path))?;
        thread::Builder::new()
            .name("quick-login".into())
            .spawn(move || {
                self.serve(&page, Instant::now() + Duration::from_secs(60));
            })?;
        Ok(())
    }

    fn serve(self, page: &str, until: Instant) {
        while Instant::now() < until {
            match self.listener.accept() {
                Ok((mut stream, peer)) => {
                    if peer.ip() == LOCAL && self.accepts(&mut stream, until).unwrap_or(false) {
                        let _ = stream.write_all(page.as_bytes());
                        return;
                    }
                    let _ = stream.write_all(
                        b"HTTP/1.1 403 Forbidden\r\nConnection: close\r\nContent-Length: 0\r\n\r\n",
                    );
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(15))
                }
                Err(_) => break,
            }
        }
    }

    fn accepts(&self, stream: &mut TcpStream, until: Instant) -> Result<bool> {
        stream.set_nonblocking(false)?;
        stream.set_write_timeout(Some(Duration::from_secs(1)))?;
        let deadline = until.min(Instant::now() + Duration::from_secs(2));
        let mut buf = [0; 16384];
        let mut used = 0;
        while used < buf.len() && Instant::now() < deadline {
            stream.set_read_timeout(Some(deadline.saturating_duration_since(Instant::now())))?;
            let n = stream.read(&mut buf[used..])?;
            ensure!(n > 0);
            used += n;
            let mut headers = [httparse::EMPTY_HEADER; 64];
            let mut req = httparse::Request::new(&mut headers);
            if let httparse::Status::Complete(end) = req.parse(&buf[..used])? {
                let mut hosts = req
                    .headers
                    .iter()
                    .filter(|h| h.name.eq_ignore_ascii_case("host"));
                let host = format!("{LOCAL}:{}", self.port);
                return Ok(end == used
                    && Instant::now() < until
                    && req.method == Some("GET")
                    && req.path == Some(&self.path)
                    && hosts.next().is_some_and(|h| h.value == host.as_bytes())
                    && hosts.next().is_none()
                    && req
                        .headers
                        .iter()
                        .all(|h| match h.name.to_ascii_lowercase().as_str() {
                            "origin" | "referer" | "purpose" | "sec-purpose"
                            | "transfer-encoding" | "content-length" => false,
                            "sec-fetch-site" => h.value == b"none",
                            "sec-fetch-dest" => h.value == b"document",
                            "sec-fetch-mode" => h.value == b"navigate",
                            _ => true,
                        }));
            }
        }
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_page_only_once_for_direct_navigation() -> Result<()> {
        let launch = Launch::bind()?;
        let address = launch.listener.local_addr()?;
        let host = address.to_string();
        let path = launch.path.clone();
        let password = "test-0123456789_";
        launch.start(password, |url| {
            assert_eq!(url, format!("http://{host}{path}"));
            assert!(!url.contains(password));
            Ok(())
        })?;
        let get = |method: &str, target: &str, headers: &str| -> Result<String> {
            let mut stream = TcpStream::connect_timeout(&address, Duration::from_secs(2))?;
            stream.set_read_timeout(Some(Duration::from_secs(4)))?;
            write!(
                stream,
                "{method} {target} HTTP/1.1\r\nHost: {headers}\r\n\r\n"
            )?;
            let mut response = String::new();
            stream.read_to_string(&mut response)?;
            Ok(response)
        };
        for response in [
            get("HEAD", &path, &host)?,
            get("GET", "/", &host)?,
            get("GET", &path, "other.invalid")?,
            get("GET", &path, &format!("{host}\r\nHost: {host}"))?,
            get(
                "GET",
                &path,
                &format!("{host}\r\nOrigin: https://other.invalid"),
            )?,
            get(
                "GET",
                &path,
                &format!("{host}\r\nSec-Fetch-Site: cross-site"),
            )?,
            get("GET", &path, &format!("{host}\r\nSec-Purpose: prefetch"))?,
        ] {
            assert!(response.starts_with("HTTP/1.1 403") && !response.contains(password));
        }
        let response = get(
            "GET",
            &path,
            &format!("{host}\r\nSec-Fetch-Site: none\r\nSec-Fetch-Dest: document"),
        )?;
        let (headers, body) = response.split_once("\r\n\r\n").unwrap();
        assert!(headers.contains("no-store") && !headers.contains(password));
        assert!(body.contains(&format!("{SITE}/api/v1/quick/launch")));
        assert!(body.contains(password) && body.contains(".submit()"));
        assert!(get("GET", &path, &host).is_err());
        Ok(())
    }

    #[test]
    fn failed_launch_and_timeout_release_the_port() -> Result<()> {
        let launch = Launch::bind()?;
        let address = launch.listener.local_addr()?;
        assert!(
            launch
                .start("0123456789abcdef", |_| anyhow::bail!("no browser"))
                .is_err()
        );
        assert!(TcpListener::bind(address).is_ok());
        let launch = Launch::bind()?;
        let address = launch.listener.local_addr()?;
        launch.serve("", Instant::now());
        assert!(TcpListener::bind(address).is_ok());
        Ok(())
    }
}
