use crate::config::*;
use anyhow::{Context, Result, ensure};
use reqwest::{Certificate, blocking::Client, redirect::Policy};
use std::{fs, io::Read, time::Duration};
use yhteys::*;

pub const LIMIT: u64 = 1_048_576;
pub trait Fetch {
    fn fetch(&self, peer: &Peer) -> Result<Manifest>;
}
pub fn bounded(r: impl Read) -> Result<Vec<u8>> {
    let mut buf = Vec::new();
    r.take(LIMIT + 1).read_to_end(&mut buf)?;
    ensure!(buf.len() <= LIMIT as usize, "response exceeds 1 MiB");
    Ok(buf)
}
pub fn get(client: &Client, url: &str) -> Result<Vec<u8>> {
    let resp = client.get(url).send()?;
    ensure!(resp.status() == 200, "unexpected status {}", resp.status());
    bounded(resp)
}
impl Config {
    pub fn connect_at(&self, peer: &Peer, port: Option<u16>) -> Result<(Client, String, usize)> {
        let mut builder = Client::builder()
            .timeout(Duration::from_secs(10))
            .no_proxy()
            .redirect(Policy::none());
        let base = match &peer.endpoint {
            Endpoint::Https { host, ip, port } => {
                builder = builder.resolve(host, (*ip, *port).into());
                if ip.is_loopback()
                    && let Some(path) = &self.test_ca
                {
                    builder =
                        builder.add_root_certificate(Certificate::from_pem(&fs::read(path)?)?);
                }
                format!("https://{host}:{port}/")
            }
            Endpoint::Freenet { contract } => format!(
                "http://127.0.0.1:{}/v1/contract/web/{contract}/",
                port.unwrap_or(self.port()?)
            ),
        };
        let client = builder.build()?;
        // The node refreshes the extracted website on a root request.
        let refresh = if matches!(peer.endpoint, Endpoint::Freenet { .. }) {
            get(&client, &base).context("gateway refresh failed")?.len()
        } else {
            0
        };
        Ok((client, base, refresh))
    }
}
impl Fetch for Config {
    fn fetch(&self, peer: &Peer) -> Result<Manifest> {
        let (client, base, _) = self.connect_at(peer, None)?;
        let bytes = get(&client, &format!("{base}yhteys.json"))?;
        Ok(serde_json::from_slice(&bytes)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn byte_cap() {
        assert!(bounded(std::io::repeat(0)).is_err());
        assert_eq!(
            bounded(std::io::repeat(1).take(LIMIT)).unwrap().len(),
            LIMIT as usize
        );
    }
    #[test]
    fn address_policy() {
        for s in [
            "127.0.0.1",
            "169.254.169.254",
            "10.9.0.1",
            "100.64.0.1",
            "192.168.0.1",
            "0.0.0.0",
            "239.0.0.1",
        ] {
            assert!(!public(s.parse().unwrap()));
        }
        assert!(public("93.184.216.34".parse().unwrap()));
    }
    #[test]
    fn gateway_policy() {
        let raw = include_str!("../examples/aggregator/yhteys.toml");
        let mut cfg: Config = toml::from_str(raw).unwrap();
        cfg.validate().unwrap();
        cfg.gateway_port = None;
        assert!(cfg.validate().is_err());
        cfg.gateway_port = Some(7509);
        cfg.peers[0].endpoint = Endpoint::Freenet {
            contract: "../secret".into(),
        };
        assert!(cfg.validate().is_err());
        cfg.peers[0].endpoint = Endpoint::Https {
            host: "art.test".into(),
            port: 443,
            ip: std::net::Ipv4Addr::LOCALHOST,
        };
        assert!(cfg.validate().is_err());
        cfg.loopback = true;
        cfg.validate().unwrap();
        for host in [
            "user:password@example.test",
            "127.0.0.1",
            "art.test/evil",
            "0x7f000001",
        ] {
            cfg.peers[0].endpoint = Endpoint::Https {
                host: host.into(),
                port: 443,
                ip: std::net::Ipv4Addr::LOCALHOST,
            };
            assert!(cfg.validate().is_err());
        }
    }
}
