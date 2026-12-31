use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, fs, net::Ipv4Addr};
use yhteys::*;

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub version: u8,
    pub publication: Option<Site>,
    pub gateway_port: Option<u16>,
    #[serde(default)]
    pub loopback: bool,
    pub test_ca: Option<String>,
    #[serde(default)]
    pub peers: Vec<Peer>,
    #[serde(default)]
    pub collections: Vec<Collection>,
    #[serde(default)]
    pub targets: Vec<Target>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Site {
    pub id: Publication,
    pub name: String,
    pub sequence: u64,
    pub source: String,
    pub budget: u64,
    #[serde(default)]
    pub inventory: bool,
    pub resources: Vec<Input>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    pub path: String,
    pub payload: Payload,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Target {
    pub name: String,
    pub key: Option<String>,
    pub reader_port: Option<u16>,
    pub contract: Option<String>,
}
#[derive(Deserialize, Serialize, Clone, Debug, Eq, PartialEq)]
#[serde(tag = "transport", rename_all = "lowercase", deny_unknown_fields)]
pub enum Endpoint {
    Https {
        host: String,
        port: u16,
        ip: Ipv4Addr,
    },
    Freenet {
        contract: String,
    },
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Peer {
    pub name: String,
    pub origin: Origin,
    pub endpoint: Endpoint,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Collection {
    pub name: String,
    pub sources: Vec<String>,
    pub limit: usize,
}

pub fn public(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    !ip.is_private()
        && !ip.is_loopback()
        && !ip.is_link_local()
        && !ip.is_documentation()
        && a != 0
        && a < 224
        && !(a == 100 && (64..128).contains(&b))
        && !(a == 198 && matches!(b, 18 | 19))
        && !(a == 192 && ((b == 0 && c == 0) || (b == 88 && c == 99)))
}
fn contract_ok(id: &str) -> bool {
    id.len() <= 44 && bs58::decode(id).into_vec().is_ok_and(|v| v.len() == 32)
}
impl Config {
    pub fn load() -> Result<Self> {
        let cfg: Self =
            toml::from_str(&fs::read_to_string("yhteys.toml").context("run yhteys init first")?)
                .map_err(|e| anyhow::anyhow!("invalid yhteys.toml at bytes {:?}", e.span()))?;
        cfg.validate()?;
        Ok(cfg)
    }
    pub fn port(&self) -> Result<u16> {
        self.gateway_port
            .filter(|n| *n > 0)
            .context("set gateway_port for local Freenet node")
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(self.version == 0, "unsupported config version");
        ensure!(
            self.test_ca.is_none() || self.loopback,
            "test_ca requires loopback"
        );
        if let Some(s) = &self.publication {
            ensure!(
                token(&s.id.0)
                    && path_ok(&s.source)
                    && !s.source.starts_with("dist-data")
                    && !s.source.starts_with("dist-feed")
                    && s.budget > 0
                    && s.budget <= 45_000_000
                    && !s.resources.is_empty()
                    && !s.name.trim().is_empty()
                    && (1..=9007199254740991).contains(&s.sequence),
                "invalid publication"
            );
            let mut ids = BTreeSet::new();
            for r in &s.resources {
                r.payload.validate()?;
                ensure!(
                    path_ok(&r.path) && r.path.ends_with(".html") && ids.insert(&r.payload.id),
                    "invalid resource path or id"
                );
            }
        }
        let mut names = BTreeSet::new();
        for t in &self.targets {
            ensure!(
                token(&t.name) && names.insert(&t.name),
                "invalid target name"
            );
            if let Some(reader) = t.reader_port {
                ensure!(
                    t.key.is_some() && reader != 0 && reader != self.port()?,
                    "reader requires a different Freenet peer"
                );
            }
            match (&t.key, &t.contract) {
                (Some(k), Some(c)) if token(k) && contract_ok(c) => {
                    self.port()?;
                }
                (None, None) => (),
                _ => anyhow::bail!("Freenet needs both key alias and pinned contract"),
            }
        }
        names.clear();
        for p in &self.peers {
            ensure!(token(&p.name) && names.insert(&p.name), "invalid peer name");
            p.origin.validate()?;
            match &p.endpoint {
                Endpoint::Freenet { contract } => {
                    self.port()?;
                    ensure!(contract_ok(contract), "invalid contract")
                }
                Endpoint::Https { host, port, ip } => {
                    ensure!(
                        *port > 0
                            && host.len() <= 253
                            && host.split('.').all(|s| !s.is_empty()
                                && s.len() <= 63
                                && !s.starts_with('-')
                                && !s.ends_with('-')
                                && s.bytes().all(|b| b.is_ascii_lowercase()
                                    || b.is_ascii_digit()
                                    || b == b'-')),
                        "invalid HTTPS host"
                    );
                    let url = reqwest::Url::parse(&format!("https://{host}"))?;
                    ensure!(
                        url.host_str() == Some(host) && url.domain().is_some(),
                        "use a DNS hostname with a pinned IPv4 address"
                    );
                    ensure!(
                        public(*ip) || (self.loopback && ip.is_loopback()),
                        "blocked address"
                    )
                }
            }
        }
        let mut seen = BTreeSet::new();
        for c in &self.collections {
            ensure!(
                token(&c.name)
                    && seen.insert(&c.name)
                    && !c.sources.is_empty()
                    && c.limit > 0
                    && c.sources.iter().all(|s| names.contains(s)),
                "invalid collection or unknown source"
            )
        }
        Ok(())
    }
}
