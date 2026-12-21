//! The OpenSSH ProxyCommand child is this same executable. No caller-supplied
//! command strings or proxy credentials are evaluated by a local shell.
use crate::connection::check_address;
use crate::i18n::tr;
use anyhow::{Context, Result, bail, ensure};
use std::{
    io::{self, Read, Write},
    net::{Shutdown, SocketAddr, TcpStream, ToSocketAddrs},
    thread,
    time::Duration,
};

pub fn command(scheme: &str, proxy: &str, port: u16, dest: &str, target: u16) -> Result<String> {
    check_address(proxy)?;
    check_address(dest)?;
    ensure!(
        matches!(scheme, "socks5" | "http") && port > 0 && target > 0,
        tr("Invalid proxy settings")
    );
    let exe = std::env::current_exe()?
        .to_string_lossy()
        .replace('\\', "/");
    ensure!(
        !exe.contains(['%', '"', '`', '$', '!', '^', '&', '|', '<', '>']),
        tr("Move the app to a path without special characters before using a proxy.")
    );
    Ok(format!(
        "ProxyCommand=\"{exe}\" --proxy {scheme} {proxy} {port} {dest} {target}"
    ))
}

fn negotiate(stream: &mut (impl Read + Write), scheme: &str, host: &str, port: u16) -> Result<()> {
    check_address(host)?;
    match scheme {
        "socks5" => {
            stream.write_all(&[5, 1, 0])?;
            let mut response = [0; 2];
            stream.read_exact(&mut response)?;
            ensure!(
                response == [5, 0],
                tr("The SOCKS5 proxy requires authentication or refused the connection.")
            );
            let mut request = vec![5, 1, 0];
            match host.parse::<std::net::IpAddr>() {
                Ok(std::net::IpAddr::V4(ip)) => {
                    request.push(1);
                    request.extend(ip.octets())
                }
                Ok(std::net::IpAddr::V6(ip)) => {
                    request.push(4);
                    request.extend(ip.octets())
                }
                Err(_) => {
                    request.extend([3, host.len().try_into()?]);
                    request.extend(host.as_bytes())
                }
            }
            request.extend(port.to_be_bytes());
            stream.write_all(&request)?;
            let mut reply = [0; 4];
            stream.read_exact(&mut reply)?;
            ensure!(
                reply[..3] == [5, 0, 0],
                tr("The SOCKS5 proxy rejected the destination.")
            );
            let n = match reply[3] {
                1 => 4,
                4 => 16,
                3 => {
                    let mut len = [0];
                    stream.read_exact(&mut len)?;
                    len[0] as usize
                }
                _ => bail!(tr("Invalid proxy address type")),
            };
            stream.read_exact(&mut vec![0; n + 2])?;
        }
        "http" => {
            let authority = if host.contains(':') {
                format!("[{host}]:{port}")
            } else {
                format!("{host}:{port}")
            };
            write!(
                stream,
                "CONNECT {authority} HTTP/1.1\r\nHost: {authority}\r\n\r\n"
            )?;
            let mut header = Vec::new();
            while !header.ends_with(b"\r\n\r\n") {
                ensure!(
                    header.len() < 16384,
                    tr("Proxy response headers are too large.")
                );
                let mut byte = [0];
                stream.read_exact(&mut byte)?;
                header.push(byte[0]);
            }
            let status = String::from_utf8_lossy(&header);
            ensure!(
                status
                    .lines()
                    .next()
                    .and_then(|line| line.split_whitespace().nth(1))
                    == Some("200"),
                tr("The HTTP proxy refused the connection.")
            );
        }
        _ => bail!(tr("Invalid proxy type")),
    }
    Ok(())
}

fn connect(addresses: impl Iterator<Item = SocketAddr>, timeout: Duration) -> Result<TcpStream> {
    let addresses: Vec<_> = addresses.collect();
    let deadline = std::time::Instant::now() + timeout;
    let mut last = None;
    for (i, address) in addresses.iter().enumerate() {
        let remaining = deadline.saturating_duration_since(std::time::Instant::now());
        let slice = remaining / (addresses.len() - i) as u32;
        if slice.is_zero() {
            break;
        }
        match TcpStream::connect_timeout(address, slice) {
            Ok(stream) => return Ok(stream),
            Err(e) => last = Some(e),
        }
    }
    Err(last.context(tr("Invalid proxy address"))?.into())
}

#[test]
fn proxy_tries_remaining_addresses() {
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = server.local_addr().unwrap();
    let mut first = addr;
    first.set_port(0);
    let stream = connect([first, addr].into_iter(), Duration::from_secs(3)).unwrap();
    assert_eq!(stream.peer_addr().unwrap(), addr);
}

pub fn run(args: &[String]) -> Result<()> {
    let [scheme, proxy, port, host, target] = args else {
        bail!(tr("Missing proxy parameters"))
    };
    check_address(proxy)?;
    let addr = (proxy.as_str(), port.parse::<u16>()?).to_socket_addrs()?;
    let timeout = Duration::from_secs(15);
    let mut tcp = connect(addr, timeout)?;
    tcp.set_read_timeout(Some(timeout))?;
    tcp.set_write_timeout(Some(timeout))?;
    negotiate(&mut tcp, scheme, host, target.parse()?)?;
    tcp.set_read_timeout(None)?;
    tcp.set_write_timeout(None)?;
    let mut send = tcp.try_clone()?;
    thread::spawn(move || {
        let _ = io::copy(&mut io::stdin().lock(), &mut send);
        let _ = send.shutdown(Shutdown::Write);
    });
    let mut output = io::stdout().lock();
    let mut buf = [0; 32768];
    loop {
        let n = tcp.read(&mut buf)?;
        if n == 0 {
            break;
        }
        output.write_all(&buf[..n])?;
        output.flush()?;
    }
    Ok(())
}

#[test]
fn tunnel_leaves_banner_intact() {
    use std::net::TcpListener;
    for scheme in ["http", "socks5"] {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut stream = TcpStream::connect(l.local_addr().unwrap()).unwrap();
        let worker = thread::spawn(move || {
            let (mut c, _) = l.accept().unwrap();
            if scheme == "http" {
                let expected = b"CONNECT box:22 HTTP/1.1\r\nHost: box:22\r\n\r\n";
                let mut buf = vec![0; expected.len()];
                c.read_exact(&mut buf).unwrap();
                assert_eq!(buf, expected);
                c.write_all(b"HTTP/1.1 200 OK\r\n\r\nSSH-").unwrap();
            } else {
                let mut buf = [0; 3];
                c.read_exact(&mut buf).unwrap();
                assert_eq!(buf, [5, 1, 0]);
                c.write_all(&[5, 0]).unwrap();
                let mut buf = [0; 10];
                c.read_exact(&mut buf).unwrap();
                assert_eq!(&buf, b"\x05\x01\x00\x03\x03box\x00\x16");
                c.write_all(b"\x05\x00\x00\x01\x7f\x00\x00\x01\x00\x16SSH-")
                    .unwrap();
            }
        });
        negotiate(&mut stream, scheme, "box", 22).unwrap();
        let mut banner = [0; 4];
        stream.read_exact(&mut banner).unwrap();
        assert_eq!(&banner, b"SSH-");
        worker.join().unwrap();
    }
}
