//! The reader activates one complete signed snapshot per followed source.
//! Raw publisher bytes stay outside the generated site.
use crate::{
    config::*,
    snapshot::locator,
    transport::{bounded, get},
    write_bytes, write_json,
};
use anyhow::{Context, Result, ensure};
use clap::Subcommand;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{collections::BTreeMap, fs, path::Path};
use yhteys::*;

const STATE: &str = ".yhteys/feed.json";
const MAX_BYTES: usize = 45_000_000;

#[derive(Subcommand)]
pub enum Command {
    /// Trust one configured peer. Key changes require the previous DID.
    Follow {
        name: String,
        #[arg(long)]
        replace_key: Option<String>,
        /// Explicitly permit only v0 metadata for this source.
        #[arg(long)]
        metadata_only: bool,
        /// Select a separate local Freenet gateway for this source.
        #[arg(long)]
        gateway_port: Option<u16>,
    },
    /// Refresh followed peers independently. Partial failure exits 1.
    Sync,
    /// Recheck active snapshots and emit dist-feed without any network requests.
    Build {
        #[arg(long, required = true)]
        offline: bool,
    },
}

#[derive(Serialize, Deserialize)]
struct Source {
    peer: Peer,
    gateway_port: Option<u16>,
    metadata_only: bool,
    active: Option<Head>,
    fresh: bool,
    // Remember a signed claim even if the asset transfer fails.
    claim: Option<(u64, String)>,
    conflict: bool,
}
type Sources = BTreeMap<String, Source>;

#[derive(Serialize, Deserialize)]
struct Head {
    peer: Peer,
    manifest: Manifest,
    inventory: Option<SignedInventory>,
}
impl Head {
    fn check(&self) -> Result<()> {
        if let Some(i) = &self.inventory {
            i.verify(&self.manifest, &self.peer.origin)?;
        } else {
            self.manifest.verify(&self.peer.origin)?;
        }
        Ok(())
    }
    fn sequence(&self) -> u64 {
        self.manifest.release.sequence
    }
    fn status(&self) -> &'static str {
        if self.inventory.is_some() {
            "content-verified"
        } else {
            "metadata-only"
        }
    }
    fn content(&self) -> Option<String> {
        self.inventory
            .as_ref()
            .map(|s| hash(&json(&s.inventory.files)))
    }
}

fn read(path: impl AsRef<Path>) -> Result<Vec<u8>> {
    bounded(fs::File::open(path)?)
}

fn envelopes(
    pin: &Origin,
    metadata_only: bool,
    mut load: impl FnMut(&str) -> Result<Vec<u8>>,
) -> Result<(Manifest, Option<SignedInventory>)> {
    let bytes = load("yhteys.json")?;
    let manifest: Manifest = serde_json::from_slice(&bytes)?;
    manifest.verify(pin)?;
    if metadata_only {
        return Ok((manifest, None));
    }
    ensure!(bytes == json(&manifest), "noncanonical manifest");
    let bytes = load("inventory.json")?;
    let signed: SignedInventory = serde_json::from_slice(&bytes)?;
    ensure!(bytes == json(&signed), "noncanonical inventory");
    signed.verify(&manifest, pin)?;
    Ok((manifest, Some(signed)))
}

fn assets(
    signed: &SignedInventory,
    mut load: impl FnMut(&str, &str) -> Result<Vec<u8>>,
) -> Result<()> {
    let mut total = 0;
    for (path, digest) in &signed.inventory.files {
        let data = load(path, digest)?;
        total += data.len();
        ensure!(total <= MAX_BYTES, "asset budget exceeded");
        ensure!(hash(&data) == *digest, "asset mismatch: {path}");
    }
    Ok(())
}

pub fn verify_dir(dir: &Path, pin: Origin) -> Result<()> {
    let root = dir.canonicalize()?;
    let local = |path: &str| {
        let file = root.join(path);
        ensure!(
            file.canonicalize()? == file && file.is_file(),
            "unsafe asset"
        );
        read(file)
    };
    let (m, i) = envelopes(&pin, false, local)?;
    let signed = i.unwrap();
    assets(&signed, |path, _| local(path))?;
    println!(
        "{}",
        json!({"verification":"content-verified","origin":pin,"sequence":m.release.sequence,
        "content_sha256":hash(&json(&signed.inventory.files)),
        "entries":m.release.entries.iter().map(|e|json!({"id":e.payload.id,"revision":e.revision,"path":e.path,
            "sha256":signed.inventory.files[&e.path]})).collect::<Vec<_>>()})
    );
    Ok(())
}

fn blob(digest: &str) -> String {
    format!(".yhteys/blobs/{digest}")
}

#[derive(Default)]
struct Traffic {
    fetched: usize,
    reused: usize,
    refresh: usize,
    envelopes: usize,
}

fn refresh(cfg: &Config, sources: &mut Sources, name: &str, traffic: &mut Traffic) -> Result<Head> {
    let source = sources.get_mut(name).unwrap();
    let peer = &source.peer;
    ensure!(
        cfg.peers.contains(peer),
        "peer no longer matches configuration"
    );
    let (client, base, refresh) = cfg.connect_at(peer, source.gateway_port)?;
    traffic.refresh = refresh;
    let fetch = |path: &str| get(&client, &format!("{base}{path}"));
    let (manifest, inventory) = envelopes(&peer.origin, source.metadata_only, |path| {
        let bytes = fetch(path)?;
        traffic.envelopes += bytes.len();
        Ok(bytes)
    })?;
    let next = Head {
        peer: peer.clone(),
        manifest,
        inventory,
    };
    let seq = next.sequence();
    let digest = hash(&json(&(&next.manifest, &next.inventory)));
    if let Some((highest, old)) = &source.claim {
        ensure!(seq >= *highest, "replay");
        if seq == *highest {
            source.conflict |= *old != digest;
            ensure!(
                !source.conflict,
                "conflicting revision, require higher sequence"
            );
        }
    }
    source.claim = Some((seq, digest));
    source.conflict = false;
    // Persist the high-water mark before the first potentially interrupted asset GET.
    write_json(STATE, sources)?;
    if let Some(signed) = &next.inventory {
        assets(signed, |path, digest| {
            let target = blob(digest);
            if let Ok(bytes) = read(&target)
                && hash(&bytes) == digest
            {
                traffic.reused += bytes.len();
                return Ok(bytes);
            }
            let bytes = fetch(path)?;
            traffic.fetched += bytes.len();
            ensure!(hash(&bytes) == digest, "asset mismatch: {path}");
            write_bytes(&target, &bytes)?;
            Ok(bytes)
        })?;
    }
    Ok(next)
}

pub fn run(cfg: &Config, command: Command) -> Result<()> {
    let mut sources: Sources = if Path::new(STATE).try_exists()? {
        serde_json::from_slice(&fs::read(STATE)?)?
    } else {
        Sources::new()
    };
    match command {
        Command::Follow {
            name,
            replace_key,
            metadata_only,
            gateway_port,
        } => {
            let peer = cfg
                .peers
                .iter()
                .find(|p| p.name == name)
                .context("unknown peer")?
                .clone();
            ensure!(
                gateway_port.is_none()
                    || (gateway_port != Some(0)
                        && matches!(peer.endpoint, Endpoint::Freenet { .. })),
                "invalid gateway override"
            );
            ensure!(
                !sources
                    .values()
                    .any(|s| s.peer.name != name && s.peer.origin == peer.origin),
                "already followed origin"
            );
            if let Some(s) = sources.get_mut(&name) {
                ensure!(
                    s.peer.origin.publication == peer.origin.publication
                        && s.metadata_only == metadata_only,
                    "publication or verification mode changed"
                );
                if s.peer.origin.publisher != peer.origin.publisher {
                    ensure!(
                        replace_key.as_ref() == Some(&s.peer.origin.publisher.0),
                        "approve rotation with --replace-key OLD_DID"
                    );
                    s.claim = None;
                    s.conflict = false;
                } else {
                    ensure!(replace_key.is_none(), "unchanged key");
                }
                s.peer = peer;
                s.gateway_port = gateway_port;
                s.fresh = false;
            } else {
                ensure!(replace_key.is_none(), "no previous pin");
                sources.insert(
                    name,
                    Source {
                        peer,
                        gateway_port,
                        metadata_only,
                        active: None,
                        fresh: false,
                        claim: None,
                        conflict: false,
                    },
                );
            }
            write_json(STATE, &sources)
        }
        Command::Sync => {
            ensure!(!sources.is_empty(), "follow a peer first");
            for s in sources.values_mut() {
                s.fresh = false;
            }
            write_json(STATE, &sources)?;
            let mut ok = true;
            for name in sources.keys().cloned().collect::<Vec<_>>() {
                let mut traffic = Traffic::default();
                let result = refresh(cfg, &mut sources, &name, &mut traffic);
                let s = sources.get_mut(&name).unwrap();
                match result {
                    Ok(head) => {
                        s.active = Some(head);
                        s.fresh = true;
                    }
                    Err(e) => {
                        ok = false;
                        eprintln!("{name}: {e:#}");
                    }
                }
                write_json(STATE, &sources)?;
                let s = &sources[&name];
                println!(
                    "{}",
                    json!({"source":name,"status":status(s),"asset_bytes":{"fetched":traffic.fetched,"reused":traffic.reused},
                    "envelope_bytes":traffic.envelopes,"gateway_refresh_bytes":traffic.refresh,
                    "sequence":s.active.as_ref().map(Head::sequence),"content_sha256":s.active.as_ref().and_then(Head::content)})
                );
            }
            ensure!(ok, "incomplete feed sync");
            Ok(())
        }
        Command::Build { .. } => build(&sources),
    }
}

fn status(s: &Source) -> &'static str {
    if s.active.is_none() {
        "unavailable"
    } else if s.fresh {
        "current"
    } else {
        "stale"
    }
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn anchor(origin: &Origin, id: &Resource) -> String {
    format!("item-{}", hash(&json(&(origin, id))))
}

fn build(sources: &Sources) -> Result<()> {
    ensure!(!sources.is_empty(), "follow a peer first");
    let mut page = String::from(
        "<!doctype html><html lang=en><meta charset=utf-8><meta name=viewport content='width=device-width,initial-scale=1'><title>Field exchange</title><style>body{background:#141d23;color:#f7f5ed;font:1.1rem/1.55 system-ui;max-width:42rem;margin:4rem auto;padding:1rem;overflow-wrap:anywhere}article{border-top:1px solid #698187;padding:1em 0}a,small{color:#93e4cf}strong{color:#ffd587}</style><main><h1>Field exchange</h1>",
    );
    let mut rows = Vec::new();
    let mut states = BTreeMap::new();
    let mut links = BTreeMap::new();
    for s in sources.values() {
        if let Some(h) = &s.active {
            h.check()?;
            if let Some(i) = &h.inventory {
                assets(i, |_, d| read(blob(d)))?;
            }
            for e in &h.manifest.release.entries {
                links.insert(anchor(&h.peer.origin, &e.payload.id), &e.payload.title);
            }
        }
    }
    for (name, s) in sources {
        let state = status(s);
        let verification = s.active.as_ref().map_or("unverified", Head::status);
        states.insert(
            name,
            json!({"status":state,"verification":verification,"conflict":s.conflict}),
        );
        page += &format!(
            "<p>{} · <strong>{state}</strong> · {verification}</p>",
            escape(name)
        );
        let Some(h) = &s.active else { continue };
        let r = &h.manifest.release;
        let content = h.content();
        let mut entries = r.entries.iter().collect::<Vec<_>>();
        entries.sort_by_key(|e| &e.payload.id);
        for e in entries {
            let p = &e.payload;
            let logical = format!("{}/{}", r.origin.publication.0, p.id.0);
            let id = anchor(&r.origin, &p.id);
            let location = locator(&h.peer, &e.path);
            rows.push(json!({"id":id,"logical_id":logical,"source":name,"origin":r.origin,"sequence":r.sequence,
                "revision":e.revision,"content_sha256":content,"asset_sha256":h.inventory.as_ref().map(|i|&i.inventory.files[&e.path]),
                "location":location,"payload":p,"status":state,"verification":verification}));
            page += &format!(
                "<article id='{id}'><small>{} · {logical} · {state}</small><h2>{}</h2><p>{}</p>",
                escape(&r.name),
                escape(&p.title),
                escape(&p.abstract_text)
            );
            match &h.peer.endpoint {
                Endpoint::Freenet { contract } => {
                    page += &format!("<code>{contract}/{}</code>", e.path)
                }
                Endpoint::Https { .. } => {
                    page += &format!(
                        "<a href='{}'>Read original</a>",
                        escape(location["url"].as_str().unwrap())
                    )
                }
            }
            for reference in &p.related_to {
                let target = anchor(&reference.origin, &reference.id);
                if let Some(title) = links.get(&target) {
                    page += &format!("<p>Related · <a href='#{target}'>{}</a></p>", escape(title));
                }
            }
            page += "</article>";
        }
    }
    page += "</main></html>";
    write_json(
        "dist-feed/feed.json",
        &json!({"version":1,"sources":states,"items":rows}),
    )?;
    write_bytes("dist-feed/index.html", page.as_bytes())
}
