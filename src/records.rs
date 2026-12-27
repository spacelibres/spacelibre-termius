//! Only these fields can cross the desktop / gateway boundary.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use sha2::{Digest, Sha256};

// The user-facing password cannot be used as the desktop's polling credential.
pub fn pairing_code(proof: &str) -> String {
    URL_SAFE_NO_PAD.encode(&Sha256::digest(proof.as_bytes())[..12])
}
pub fn quick_digest(password: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(
        format!("spacelibre-quick-v1/{password}").as_bytes(),
    ))
}

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Serialize, Deserialize)]
pub enum Os {
    Windows,
    #[serde(rename = "macOS")]
    Mac,
    Linux,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Peer {
    pub os: Os,
    pub ip: std::net::IpAddr,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Host {
    pub name: String,
    pub address: String,
    pub user: String,
    pub port: u16,
}

impl Host {
    pub fn same(&self, other: &Self) -> bool {
        self.address.eq_ignore_ascii_case(&other.address)
            && self.user == other.user
            && self.port == other.port
    }

    pub fn valid(&self) -> bool {
        !self.name.is_empty()
            && self.name.len() <= 128
            && !self.name.chars().any(char::is_control)
            && !self.address.is_empty()
            && self.port > 0
            && [(&self.address, ".:-_"), (&self.user, ".-_@")]
                .iter()
                .all(|(s, extra)| {
                    s.len() <= 255
                        && !s.starts_with('-')
                        && s.bytes()
                            .all(|c| c.is_ascii_alphanumeric() || extra.as_bytes().contains(&c))
                })
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub id: String,
    pub date: u64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Upload {
    pub host: Host,
    pub requests: Vec<Request>,
}

/// A desktop-encrypted record. No password or native credential field is accepted.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Capsule {
    pub host: Host,
    pub sealed: String,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    Personal {
        proof: String,
        enroll: bool,
        entries: Vec<Capsule>,
    },
    PersonalLogin {
        os: Os,
        username: String,
        proof: String,
    },
    PersonalRemove {
        proof: String,
    },
    Begin {
        os: Os,
    },
    Quick {
        os: Os,
        digest: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        port: Option<u16>,
    },
    Restore {
        os: Os,
        code: String,
    },
    Poll,
    Cancel,
    Sync {
        hosts: Vec<Upload>,
    },
    Stop,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Visit {
    pub date: u64,
    pub web: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Row {
    pub host: Host,
    pub grant: Option<String>,
    pub local: bool,
    pub visits: Vec<Visit>,
}
