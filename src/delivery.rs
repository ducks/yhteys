//! Local expectations survive a lost fdev acknowledgement. The website never
//! supplies the expected file hashes or the publisher pin.
use crate::{config::*, transport::get, write_json};
use anyhow::{Context, Result, ensure};
use reqwest::{blocking::Client, redirect::Policy};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs, io::ErrorKind, time::Duration};
use yhteys::*;

pub type Files = BTreeMap<String, String>;

#[derive(Serialize, Deserialize, PartialEq, Eq)]
pub struct Bundle {
    pub manifest: Manifest,
    #[serde(default)]
    pub inventory: Option<SignedInventory>,
    pub files: Files,
    pub contract: Option<String>,
}

impl Bundle {
    pub fn describe(&self, previous: Option<&Self>) -> Value {
        let empty = Files::new();
        let old = previous.map_or(&empty, |p| &p.files);
        let mut added = Files::new();
        let mut changed = BTreeMap::new();
        for (path, digest) in &self.files {
            match old.get(path) {
                None => {
                    added.insert(path.clone(), digest.clone());
                }
                Some(before) if before != digest => {
                    changed.insert(path, json!({"from":before,"to":digest}));
                }
                _ => (),
            }
        }
        let removed: Files = old
            .iter()
            .filter(|(p, _)| !self.files.contains_key(*p))
            .map(|(p, h)| (p.clone(), h.clone()))
            .collect();
        let r = &self.manifest.release;
        json!({"added":added,"changed":changed,"removed":removed,
            "content_sha256":hash(&json(&self.files)),
            "publisher":r.origin.publisher,
            "publisher_sha256":hash(r.origin.publisher.key().expect("signed publisher").as_bytes()),
            "revisions":r.entries.iter().map(|e| (&e.path,&e.revision)).collect::<BTreeMap<_,_>>(),
            "transfer":if previous == Some(self) {"none"} else if self.contract.is_some() {"whole-bundle"} else {"stage-only"}
        })
    }

    pub fn discovery(&self) -> Value {
        let release = &self.manifest.release;
        let entry = &release.entries[0];
        json!({"version":1, "contract":self.contract, "path":entry.path,
            "title":entry.payload.title, "publisher":release.origin.publisher,
            "manifest":self.manifest})
    }
}

#[derive(Default, Serialize, Deserialize)]
pub struct State {
    pub verified: Option<Bundle>,
    pub pending: Option<Bundle>,
    pub submitted: bool,
    pub sender_port: Option<u16>,
    pub removed: Files,
    // Stage-only and legacy targets have no independent verification.
    pub last_execution: Option<Bundle>,
}

impl State {
    pub fn load(name: &str) -> Result<Self> {
        match fs::read(format!(".yhteys/delivery/{name}.json")) {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.into()),
        }
    }
    pub fn save(&self, name: &str) -> Result<()> {
        write_json(&format!(".yhteys/delivery/{name}.json"), self)
    }
    pub fn previous(&self) -> Option<&Bundle> {
        self.pending
            .as_ref()
            .or(self.verified.as_ref())
            .or(self.last_execution.as_ref())
    }
    pub fn begin(&mut self, bundle: Bundle, sender: u16, retry: bool) -> Result<()> {
        ensure!(
            !retry || self.sender_port == Some(sender),
            "retry on original port"
        );
        self.sender_port = Some(sender);
        self.removed.retain(|p, _| !bundle.files.contains_key(p));
        if let Some(last) = &self.verified {
            for (p, h) in &last.files {
                if !bundle.files.contains_key(p) {
                    self.removed.insert(p.clone(), h.clone());
                }
            }
        }
        self.pending = Some(bundle);
        self.submitted = false;
        Ok(())
    }
    pub fn check(&self, next: &Bundle) -> Result<()> {
        if let Some(last) = self.pending.as_ref().or(self.verified.as_ref()) {
            ensure!(
                next.contract == last.contract,
                "destination changed, use a new target"
            );
            next.manifest.verify(&last.manifest.release.origin)?;
            ensure!(
                next == last || next.manifest.release.sequence > last.manifest.release.sequence,
                "advance sequence for a changed bundle"
            );
        }
        Ok(())
    }
}

pub fn verify(cfg: &Config, name: &str) -> Result<()> {
    let target = cfg
        .targets
        .iter()
        .find(|t| t.name == name)
        .context("unknown target")?;
    let port = target.reader_port.context("set reader_port")?;
    let mut state = State::load(name)?;
    ensure!(
        state.sender_port != Some(port),
        "reader matches submitting port"
    );
    let bundle = state
        .pending
        .as_ref()
        .or(state.verified.as_ref())
        .context("no attempted delivery")?;
    ensure!(target.contract == bundle.contract, "destination mismatch");
    let contract = target.contract.as_deref().unwrap();
    let base = format!("http://127.0.0.1:{port}/v1/contract/web/{contract}/");
    let client = Client::builder()
        .timeout(Duration::from_secs(8))
        .no_proxy()
        .redirect(Policy::none())
        .build()?;
    get(&client, &base).context("reader refresh failed")?;
    let bytes = get(&client, &format!("{base}yhteys.json"))?;
    let remote: Manifest = serde_json::from_slice(&bytes)?;
    let pin = &state
        .verified
        .as_ref()
        .unwrap_or(bundle)
        .manifest
        .release
        .origin;
    remote.verify(pin)?;
    ensure!(
        bytes == json(&bundle.manifest),
        "unexpected manifest or stale sequence"
    );
    if let Some(signed) = &bundle.inventory {
        signed.verify(&remote, pin)?;
        ensure!(
            get(&client, &format!("{base}inventory.json"))? == json(signed),
            "unexpected inventory"
        );
    }
    for (path, expected) in &bundle.files {
        ensure!(
            path_ok(path) && hash(&get(&client, &format!("{base}{path}"))?) == *expected,
            "content mismatch for {path}"
        );
    }
    let report = bundle.describe(state.verified.as_ref());
    for path in state.removed.keys() {
        ensure!(
            path_ok(path) && client.get(format!("{base}{path}")).send()?.status() == 404,
            "deletion not confirmed for {path}"
        );
    }
    ensure!(
        get(&client, &format!("{base}yhteys.json"))? == bytes,
        "manifest changed during read"
    );
    let seq = remote.release.sequence;
    let receipt = json!({"verified":seq,"reader_port":port,"contract":contract,
        "manifest_sha256":hash(&bytes),"details":report});
    if state.pending.is_some() {
        write_json(
            &format!(".yhteys/receipts/{name}-{seq}-verified.json"),
            &receipt,
        )?;
        state.verified = state.pending.take();
        state.submitted = false;
        state.save(name)?;
    }
    write_json(
        &format!(".yhteys/discovery/{name}.json"),
        &state.verified.unwrap().discovery(),
    )?;
    println!("{receipt}");
    Ok(())
}
