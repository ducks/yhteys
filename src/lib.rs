//! Transport-neutral v0 envelopes. Only the closed, ASCII-keyed v0 types
//! and safe integers are used for signed canonical JSON.
use chrono::DateTime;
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

#[derive(Debug, Error, PartialEq)]
pub enum Invalid {
    #[error("invalid v0 field: {0}")]
    Field(&'static str),
    #[error("publisher or publication pin mismatch")]
    Pin,
    #[error("bad signature")]
    Signature,
    #[error("revision mismatch")]
    Revision,
    #[error("rollback rejected")]
    Rollback,
    #[error("conflicting releases at equal sequence")]
    Conflict,
}
type Result<T> = std::result::Result<T, Invalid>;

macro_rules! record {
 ($name:ident {$($k:ident:$t:ty),*}) => {
 #[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
 #[serde(deny_unknown_fields)]
 pub struct $name {$(pub $k:$t),*}
 };
}
macro_rules! id {
    ($name:ident) => {
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub String);
    };
}
id!(Publisher);
id!(Publication);
id!(Resource);
record!(Origin {
    publisher: Publisher,
    publication: Publication
});
record!(Reference {
    origin: Origin,
    id: Resource
});
record!(Payload {
    id: Resource,
    title: String,
    abstract_text: String,
    published_at: String,
    kind: String,
    related_to: Vec<Reference>
});
record!(Entry {
    payload: Payload,
    revision: String,
    path: String
});
record!(Release {
    version: u8,
    origin: Origin,
    name: String,
    sequence: u64,
    entries: Vec<Entry>
});
record!(Manifest {
    release: Release,
    signature: String
});

pub fn token(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
}
pub fn path_ok(path: &str) -> bool {
    path.len() <= 240
        && path.split('/').all(|s| {
            !s.is_empty()
                && !s.starts_with('.')
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
        })
}
pub fn hash(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}
pub fn json<T: Serialize>(t: &T) -> Vec<u8> {
    serde_json::to_vec(&serde_json::to_value(t).expect("JSON model")).expect("JSON serialization")
}
fn message(domain: &[u8], value: &impl Serialize) -> Vec<u8> {
    [domain, json(value).as_slice()].concat()
}
impl Publisher {
    pub fn from_key(k: &VerifyingKey) -> Self {
        Self(format!(
            "did:key:z{}",
            bs58::encode([&[0xed, 1][..], k.as_bytes()].concat()).into_string()
        ))
    }
    pub fn key(&self) -> Result<VerifyingKey> {
        let bad = Invalid::Field("did:key");
        let mut b = [0; 34];
        if self.0.len() > 64
            || self
                .0
                .strip_prefix("did:key:z")
                .and_then(|s| bs58::decode(s).onto(&mut b[..]).ok())
                != Some(34)
            || b[..2] != [0xed, 1]
        {
            return Err(bad);
        }
        let k = VerifyingKey::from_bytes(b[2..].try_into().unwrap())
            .map_err(|_| Invalid::Field("key"))?;
        if k.is_weak() {
            return Err(bad);
        }
        Ok(k)
    }
}
impl Origin {
    pub fn validate(&self) -> Result<()> {
        self.publisher.key()?;
        if !token(&self.publication.0) {
            return Err(Invalid::Field("publication"));
        }
        Ok(())
    }
}
impl Payload {
    pub fn validate(&self) -> Result<()> {
        if !token(&self.id.0) || !token(&self.kind) || self.title.trim().is_empty() {
            return Err(Invalid::Field("payload"));
        }
        let date = DateTime::parse_from_rfc3339(&self.published_at)
            .map_err(|_| Invalid::Field("published_at"))?;
        if self.published_at.len() != 20
            || date.to_rfc3339_opts(chrono::SecondsFormat::Secs, true) != self.published_at
        {
            return Err(Invalid::Field("UTC seconds"));
        }
        for link in &self.related_to {
            link.origin.validate()?;
            if !token(&link.id.0) {
                return Err(Invalid::Field("related_to"));
            }
        }
        Ok(())
    }

    pub fn revision(&self) -> String {
        hash(&message(b"yhteys/resource/v0\0", self))
    }
}
impl Release {
    pub fn compare(&self, old: &Self) -> Result<()> {
        if self.origin != old.origin {
            return Err(Invalid::Pin);
        }
        if self.sequence < old.sequence {
            return Err(Invalid::Rollback);
        }
        if self.sequence == old.sequence && self != old {
            return Err(Invalid::Conflict);
        }
        Ok(())
    }
    pub fn sign(self, key: &SigningKey) -> Result<Manifest> {
        let signature = hex::encode(key.sign(&message(b"yhteys/release/v0\0", &self)).to_bytes());
        let signed = Manifest {
            release: self,
            signature,
        };
        signed.verify(&signed.release.origin)?;
        Ok(signed)
    }
}
impl Manifest {
    pub fn verify(&self, pin: &Origin) -> Result<()> {
        let r = &self.release;
        if &r.origin != pin {
            return Err(Invalid::Pin);
        }
        pin.validate()?;
        if r.version != 0
            || !(1..=9007199254740991).contains(&r.sequence)
            || r.name.trim().is_empty()
            || r.entries.is_empty()
        {
            return Err(Invalid::Field("version, sequence, name or entries"));
        }
        let mut ids = std::collections::BTreeSet::new();
        for e in &r.entries {
            let p = &e.payload;
            if !ids.insert(&p.id) || !path_ok(&e.path) || !e.path.ends_with(".html") {
                return Err(Invalid::Field("resource"));
            }
            p.validate()?;
            if e.revision != p.revision() {
                return Err(Invalid::Revision);
            }
        }
        let sig = hex::decode(&self.signature)
            .ok()
            .filter(|b| hex::encode(b) == self.signature)
            .and_then(|b| Signature::from_slice(&b).ok())
            .ok_or(Invalid::Signature)?;
        pin.publisher
            .key()?
            .verify_strict(&message(b"yhteys/release/v0\0", r), &sig)
            .map_err(|_| Invalid::Signature)
    }
}

// A closed, detached commitment to one v0 manifest and its complete asset set.
record!(Inventory {
    version: u8,
    origin: Origin,
    sequence: u64,
    manifest_sha256: String,
    files: std::collections::BTreeMap<String,String>
});
record!(SignedInventory {
    inventory: Inventory,
    signature: String
});
const INVENTORY_DOMAIN: &[u8] = b"yhteys/inventory/v1\0";

impl SignedInventory {
    pub fn sign(
        m: &Manifest,
        files: std::collections::BTreeMap<String, String>,
        key: &SigningKey,
    ) -> Result<Self> {
        let inventory = Inventory {
            version: 1,
            origin: m.release.origin.clone(),
            sequence: m.release.sequence,
            manifest_sha256: hash(&json(m)),
            files,
        };
        let signature = hex::encode(key.sign(&message(INVENTORY_DOMAIN, &inventory)).to_bytes());
        let signed = Self {
            inventory,
            signature,
        };
        signed.verify(m, &m.release.origin)?;
        Ok(signed)
    }
    pub fn verify(&self, m: &Manifest, pin: &Origin) -> Result<()> {
        m.verify(pin)?;
        let i = &self.inventory;
        if i.version != 1
            || &i.origin != pin
            || i.sequence != m.release.sequence
            || i.manifest_sha256 != hash(&json(m))
            || i.files.len() > 1024
            || !i.files.contains_key("index.html")
            || !m
                .release
                .entries
                .iter()
                .all(|e| i.files.contains_key(&e.path))
            || !i.files.iter().all(|(path, digest)| {
                path_ok(path)
                    && path.split('/').count() <= 32
                    && matches!(
                        path.rsplit_once('.'),
                        Some((_, "html" | "css" | "png" | "jpg" | "webp" | "gif" | "ico"))
                    )
                    && digest.len() == 64
                    && digest
                        .bytes()
                        .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
            })
        {
            return Err(Invalid::Revision);
        }
        let sig = hex::decode(&self.signature)
            .ok()
            .filter(|b| hex::encode(b) == self.signature)
            .and_then(|b| Signature::from_slice(&b).ok())
            .ok_or(Invalid::Signature)?;
        pin.publisher
            .key()?
            .verify_strict(&message(INVENTORY_DOMAIN, i), &sig)
            .map_err(|_| Invalid::Signature)
    }
}
