//! Read-only display of public keys recorded by OpenSSH. Trust decisions stay
//! with ssh.exe. Do not expose comments or the key blob to the web view.
use base64::{
    Engine,
    engine::general_purpose::{STANDARD, STANDARD_NO_PAD},
};
use serde::Serialize;
use sha2::{Digest, Sha256};

#[derive(Debug, Serialize)]
pub struct Record<'a> {
    pub host: &'a str,
    pub algorithm: &'a str,
    pub marker: Option<&'a str>,
    pub fingerprint: String,
}
fn record(line: &str) -> Option<Record<'_>> {
    let mut fields = line.split_ascii_whitespace();
    let first = fields.next()?;
    let (host, marker) = match first {
        "@cert-authority" | "@revoked" => (fields.next()?, Some(first)),
        s if s.starts_with(['#', '@']) => return None,
        host => (host, None),
    };
    let algorithm = fields.next()?;
    let encoded = fields.next()?;
    let blob = STANDARD
        .decode(encoded)
        .or_else(|_| STANDARD_NO_PAD.decode(encoded))
        .ok()?;
    // The SSH wire format starts with the length and bytes of the key type.
    let len = u32::from_be_bytes(blob.get(..4)?.try_into().ok()?) as usize;
    if len != algorithm.len()
        || blob.get(4..4 + len)? != algorithm.as_bytes()
        || blob.len() <= 4 + len
    {
        return None;
    }
    let digest = STANDARD_NO_PAD.encode(Sha256::digest(&blob));
    Some(Record {
        host,
        algorithm,
        marker,
        fingerprint: format!("SHA256:{digest}"),
    })
}
pub fn records(text: &str) -> Vec<Record<'_>> {
    text.trim_start_matches('\u{feff}')
        .lines()
        .filter_map(record)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connection::ssh;
    use std::process::Command;

    #[test]
    fn malformed_lines_do_not_become_keys() {
        for entry in [
            "",
            "   # comment",
            "host ssh-rsa %",
            "invalid",
            "@revoked host key",
            "host ssh-ed25519 AAAAB3NzaC1yc2E=",
            "host ssh-rsa /////w==",
            "host ssh-rsa AAAAB3NzaC1yc2E=",
        ] {
            assert!(record(entry).is_none(), "{entry}");
        }
    }

    #[test]
    #[ignore = "requires Windows OpenSSH"]
    fn fingerprints_match_openssh() -> anyhow::Result<()> {
        let temp = tempfile::tempdir()?;
        let keygen = || {
            let mut cmd = Command::new(ssh("ssh-keygen.exe"));
            cmd.current_dir(temp.path());
            cmd
        };
        assert!(
            keygen()
                .args([
                    "-q", "-t", "ed25519", "-f", "test", "-N", "", "-C", "fixture"
                ])
                .status()?
                .success()
        );
        let public = std::fs::read_to_string(temp.path().join("test.pub"))?;
        let output = keygen()
            .args(["-l", "-E", "sha256", "-f", "test.pub"])
            .output()?;
        assert!(output.status.success());
        let expected = std::str::from_utf8(&output.stdout)?
            .split_whitespace()
            .nth(1)
            .unwrap();
        let contents = format!(
            "# ignored\n[example.test]:2222 {public}@revoked host,alias {public}@cert-authority *.example.test {public}|1|masked|identifier {public}"
        );
        let rows = records(&contents);
        assert_eq!(rows.len(), 4);
        assert!(
            rows.iter()
                .all(|k| k.fingerprint == expected && k.algorithm == "ssh-ed25519")
        );
        assert_eq!(rows[0].host, "[example.test]:2222");
        assert_eq!(rows[1].marker, Some("@revoked"));
        assert_eq!(rows[1].host, "host,alias");
        assert_eq!(rows[2].marker, Some("@cert-authority"));
        assert_eq!(rows[3].host, "|1|masked|identifier");
        Ok(())
    }
}
