use crate::{config::*, transport::Fetch, write_json};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};
use yhteys::*;

const CACHE: &str = ".yhteys/cache.json";
#[derive(Default, Serialize, Deserialize)]
pub struct Cache {
    heads: BTreeMap<String, Manifest>,
    observations: BTreeMap<String, Observation>,
    // A fork stays blocked when either mirror disappears on the next sync.
    #[serde(default)]
    conflicts: BTreeMap<String, u64>,
}
#[derive(Serialize, Deserialize)]
struct Observation {
    verified_digest: String,
    fetched_at: u64,
    fresh: bool,
}
fn key(x: &impl Serialize) -> String {
    hash(&json(x))
}
impl Cache {
    pub fn read() -> Result<Self> {
        if !Path::new(CACHE).try_exists()? {
            return Ok(Self::default());
        }
        let cache: Self = serde_json::from_slice(&fs::read(CACHE)?)?;
        for (id, m) in &cache.heads {
            m.verify(&m.release.origin)?;
            ensure!(*id == key(&m.release.origin), "corrupt cache index");
        }
        Ok(cache)
    }
    pub fn save(&self) -> Result<()> {
        write_json(CACHE, self)
    }
    pub fn sync(
        &mut self,
        cfg: &Config,
        net: &impl Fetch,
        clock: impl Fn() -> u64,
    ) -> Result<bool> {
        let mut ok = true;
        for obs in self.observations.values_mut() {
            obs.fresh = false;
        }
        let mut accepted = Vec::new();
        let mut claims = BTreeMap::new();
        for p in &cfg.peers {
            let id = key(&p.origin);
            let result = net.fetch(p).and_then(|m| {
                m.verify(&p.origin)?;
                if let Some(old) = self.heads.get(&id) {
                    match m.release.compare(&old.release) {
                        Err(Invalid::Conflict) => self.quarantine(&id, old.release.sequence),
                        other => other?,
                    }
                }
                Ok(m)
            });
            match result {
                Err(e) => {
                    ok = false;
                    let last = self.observations.get(&key(p)).map(|o| o.fetched_at);
                    eprintln!("{}: {e:#}, last verified Unix seconds {last:?}", p.name);
                }
                Ok(m) => {
                    let digest = key(&m.release);
                    let claim = claims
                        .entry((id.clone(), m.release.sequence))
                        .or_insert_with(|| digest.clone());
                    if *claim != digest {
                        self.quarantine(&id, m.release.sequence);
                    }
                    accepted.push((p, id, m, clock()));
                }
            }
        }
        for (p, id, m, now) in accepted {
            if let Some(sequence) = self.conflicts.get(&id)
                && m.release.sequence <= *sequence
            {
                eprintln!(
                    "{}: conflicting signed releases at sequence {sequence}, require a higher sequence",
                    p.name
                );
                ok = false;
                continue;
            }
            if let Some(old) = self.heads.get(&id)
                && m.release.sequence < old.release.sequence
            {
                ok = false;
                eprintln!("{}: behind newest release", p.name);
                continue;
            }
            self.observations.insert(
                key(p),
                Observation {
                    verified_digest: key(&m),
                    fetched_at: now,
                    fresh: true,
                },
            );
            eprintln!(
                "{}: verified sequence {} (metadata only)",
                p.name, m.release.sequence
            );
            self.heads.insert(id, m);
        }
        self.conflicts.retain(|id, seq| {
            self.heads
                .get(id)
                .is_none_or(|head| head.release.sequence <= *seq)
        });
        for p in &cfg.peers {
            if let Some(o) = self.observations.get(&key(p))
                && o.fresh
                && !self.matches(p, false)
            {
                eprintln!("{}: superseded in this sync", p.name);
                ok = false;
            }
        }

        Ok(ok)
    }
    fn quarantine(&mut self, id: &str, sequence: u64) {
        let blocked = self.conflicts.entry(id.to_owned()).or_default();
        *blocked = (*blocked).max(sequence);
    }
    fn matches(&self, p: &Peer, stale: bool) -> bool {
        if self.conflicts.contains_key(&key(&p.origin)) {
            return false;
        }
        self.observations.get(&key(p)).is_some_and(|o| {
            (stale || o.fresh)
                && self
                    .heads
                    .get(&key(&p.origin))
                    .is_some_and(|m| key(m) == o.verified_digest)
        })
    }
    pub fn resolve(&self, cfg: &Config, reference: &Reference) -> Result<Value> {
        for p in &cfg.peers {
            if p.origin == reference.origin && self.matches(p, false) {
                let m = &self.heads[&key(&p.origin)];
                if let Some(e) = m
                    .release
                    .entries
                    .iter()
                    .find(|e| e.payload.id == reference.id)
                {
                    return Ok(
                        json!({"verification":"metadata-only","reference":reference,"revision":e.revision,"locator":locator(p,&e.path),"payload":e.payload}),
                    );
                }
            }
        }
        anyhow::bail!("no fresh verified release for this resource")
    }
    pub fn render(&self, cfg: &Config, stale: bool) -> Result<BTreeMap<String, Value>> {
        let mut files = BTreeMap::new();
        let mut locks = BTreeMap::new();
        let mut network = Vec::new();
        for p in &cfg.peers {
            if self.matches(p, stale) {
                let m = &self.heads[&key(&p.origin)];
                locks.insert(&p.name, key(m));
                network.push(json!({"verification":"metadata-only","peer":p.name,"origin":p.origin,"sequence":m.release.sequence,"manifest_sha256":key(m),"endpoint":locator(p,"yhteys.json")}));
            }
        }
        files.insert(
            "network.json".into(),
            json!({"version":0,"verified":network}),
        );
        for c in &cfg.collections {
            let mut rows = Vec::new();
            let mut seen = BTreeSet::new();
            for p in cfg.peers.iter().filter(|p| c.sources.contains(&p.name)) {
                let id = key(&p.origin);
                if !seen.insert(id.clone()) {
                    continue;
                }
                ensure!(
                    !self.conflicts.contains_key(&id),
                    "signed conflict for {}, require a higher sequence",
                    p.name
                );
                let m = self
                    .heads
                    .get(&id)
                    .context("missing verified publication")?;
                let r = &m.release;
                let mirrors: Vec<_> = cfg
                    .peers
                    .iter()
                    .filter(|m| {
                        m.origin == p.origin
                            && c.sources.contains(&m.name)
                            && locks.contains_key(&m.name)
                    })
                    .collect();
                for e in &r.entries {
                    let mut locations = vec![];
                    for mirror in &mirrors {
                        let loc = locator(mirror, &e.path);
                        if !locations.contains(&loc) {
                            locations.push(loc);
                        }
                    }
                    ensure!(
                        !locations.is_empty(),
                        "no current mirror for {} (check sync or use --allow-stale)",
                        p.name
                    );
                    let row = json!({
                        "origin": p.origin, "name": r.name, "payload": e.payload,
                        "verification":"metadata-only","revision": e.revision, "locations": locations, "display": locations[0]
                    });
                    rows.push((
                        &e.payload.published_at,
                        &p.origin.publisher,
                        &p.origin.publication,
                        &e.payload.id,
                        row,
                    ));
                }
            }
            rows.sort_by(|a, b| b.0.cmp(a.0).then((a.1, a.2, a.3).cmp(&(b.1, b.2, b.3))));
            files.insert(format!("collections/{}.json",c.name),json!({"version":0,"items":rows.into_iter().take(c.limit).map(|v|v.4).collect::<Vec<_>>() }));
        }
        let digests: BTreeMap<_, _> = files.iter().map(|(k, v)| (k.clone(), key(v))).collect();
        files.insert(
            "lock.json".into(),
            json!({"version":0,"manifests":locks,"outputs":digests,"collections":cfg.collections}),
        );
        Ok(files)
    }
    pub fn build(&self, cfg: &Config, stale: bool, locked: bool) -> Result<()> {
        let mut files = self.render(cfg, stale)?;
        let lock = files.remove("lock.json").unwrap();
        if locked {
            ensure!(
                fs::read("dist-data/lock.json")? == json(&lock),
                "snapshot lock mismatch"
            )
        }
        for (path, value) in files {
            write_json(&format!("dist-data/{path}"), &value)?;
        }
        write_json("dist-data/lock.json", &lock)
    }
}
pub fn locator(p: &Peer, path: &str) -> Value {
    match &p.endpoint {
        Endpoint::Https { host, port, .. } => {
            json!({"transport":"https","url":format!("https://{host}:{port}/{path}")})
        }
        Endpoint::Freenet { contract } => {
            json!({"transport":"freenet","contract":contract,"path":path})
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::SigningKey;
    struct Mock(BTreeMap<String, Manifest>);
    impl Fetch for Mock {
        fn fetch(&self, p: &Peer) -> Result<Manifest> {
            self.0.get(&p.name).cloned().context("offline")
        }
    }
    fn signed(seed: u8, sequence: u64, title: &str) -> Manifest {
        // Ephemeral test identities only.
        let k = SigningKey::from_bytes(&[seed; 32]);
        let mut release =
            serde_json::from_str::<Manifest>(include_str!("../specs/v0/examples/art.json"))
                .unwrap()
                .release;
        release.origin.publisher = Publisher::from_key(&k.verifying_key());
        release.sequence = sequence;
        let entry = &mut release.entries[0];
        entry.payload.title = title.to_string();
        entry.revision = entry.payload.revision();
        release.sign(&k).unwrap()
    }
    fn config(a: &Manifest, b: &Manifest) -> Config {
        let mut c: Config =
            toml::from_str(include_str!("../examples/aggregator/yhteys.toml")).unwrap();
        c.peers[0].origin = a.release.origin.clone();
        c.peers[1].origin = b.release.origin.clone();
        c
    }
    #[test]
    fn dedup_freshness_and_supersession() {
        let mut cache = Cache::default();
        let m = signed(1, 1, "First");
        let cfg = config(&m, &m);
        let mut net = Mock(BTreeMap::from([
            ("kiln".into(), m.clone()),
            ("notes".into(), m),
        ]));
        assert!(cache.sync(&cfg, &net, || 1).unwrap());
        let f = cache.render(&cfg, false).unwrap();
        let items = &f["collections/everything.json"]["items"];
        assert_eq!(items.as_array().unwrap().len(), 1);
        assert_eq!(items[0]["locations"].as_array().unwrap().len(), 2);
        net.0.remove("notes");
        net.0.insert("kiln".into(), signed(1, 2, "New"));
        assert!(!cache.sync(&cfg, &net, || 2).unwrap());
        let fresh = cache.render(&cfg, true).unwrap();
        assert_eq!(
            fresh["network.json"]["verified"].as_array().unwrap().len(),
            1
        );
        net.0.clear();
        assert!(!cache.sync(&cfg, &net, || 3).unwrap());
        assert!(cache.render(&cfg, false).is_err());
        assert_eq!(fresh, cache.render(&cfg, true).unwrap());
        net.0.insert("kiln".into(), signed(1, 1, "First"));
        assert!(!cache.sync(&cfg, &net, || 4).unwrap());
        assert_eq!(fresh, cache.render(&cfg, true).unwrap());
    }
    #[test]
    fn reject_equivocation() {
        let mut cache = Cache::default();
        let a = signed(1, 1, "First");
        let b = signed(1, 1, "Second");
        let c = config(&a, &b);
        let net = Mock(BTreeMap::from([("kiln".into(), a), ("notes".into(), b)]));
        assert!(!cache.sync(&c, &net, || 0).unwrap());
        assert!(cache.heads.is_empty());
    }
    #[test]
    fn conflict_survives_cache_reload_and_missing_mirror() {
        for previously_seen in [false, true] {
            let a = signed(1, 2, "First");
            let b = signed(1, 2, "Different");
            let cfg = config(&a, &b);
            let mut cache = Cache::default();
            let mut net = Mock(BTreeMap::from([
                ("kiln".into(), a.clone()),
                ("notes".into(), a),
            ]));
            if previously_seen {
                assert!(cache.sync(&cfg, &net, || 1).unwrap());
            }
            net.0.insert("notes".into(), b);
            assert!(!cache.sync(&cfg, &net, || 2).unwrap());
            let mut cache: Cache = serde_json::from_slice(&json(&cache)).unwrap();
            net.0.remove("notes");
            assert!(!cache.sync(&cfg, &net, || 3).unwrap());
            assert!(cache.render(&cfg, true).is_err());
            let reference = Reference {
                origin: cfg.peers[0].origin.clone(),
                id: Resource("o93".into()),
            };
            assert!(cache.resolve(&cfg, &reference).is_err());
            let repaired = signed(1, 3, "Repaired");
            net.0.insert("kiln".into(), repaired.clone());
            net.0.insert("notes".into(), repaired);
            assert!(cache.sync(&cfg, &net, || 4).unwrap());
            assert_eq!(
                cache.resolve(&cfg, &reference).unwrap()["payload"]["title"],
                "Repaired"
            );
            assert!(cache.conflicts.is_empty());
        }
    }
    #[test]
    fn identical_content_distinct_publishers_sorted_by_pin() {
        let mut cache = Cache::default();
        let a = signed(1, 1, "Equal");
        let b = signed(2, 1, "Equal");
        let mut c = config(&a, &b);
        let net = Mock(BTreeMap::from([("kiln".into(), a), ("notes".into(), b)]));
        assert!(cache.sync(&c, &net, || 42).unwrap());
        let name = "collections/everything.json";
        let rows = cache.render(&c, false).unwrap()[name].clone();
        c.peers.reverse();
        assert_eq!(rows, cache.render(&c, false).unwrap()[name]);
        let items = rows["items"].as_array().unwrap();
        assert_eq!(items.len(), 2);
        assert!(
            items[0]["origin"]["publisher"].as_str() < items[1]["origin"]["publisher"].as_str()
        );
        assert_eq!(items[0]["revision"], items[1]["revision"]);
    }
}
