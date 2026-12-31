use ed25519_dalek::SigningKey;
use std::collections::BTreeMap;
use yhteys::*;

fn sample() -> (SigningKey, Manifest, BTreeMap<String, String>) {
    let key = SigningKey::generate(&mut rand_core::OsRng);
    let m: Manifest =
        serde_json::from_slice(include_bytes!("../specs/lighthouse/a/yhteys.json")).unwrap();
    let mut r = m.release;
    r.origin.publisher = Publisher::from_key(&key.verifying_key());
    let files = BTreeMap::from([
        ("index.html".into(), hash(b"home")),
        ("news/flood.html".into(), hash(b"body")),
    ]);
    (key.clone(), r.sign(&key).unwrap(), files)
}

#[test]
fn inventory_rejects_unsafe_signed_names_and_incomplete_coverage() {
    let (key, m, files) = sample();
    for name in [
        "../x.css",
        "a/../x.css",
        "/x.css",
        "a%2fx.css",
        "a\\x.css",
        "a//x.css",
        ".env.css",
        "inventory.json",
        "yhteys.json",
        "x.js",
        "a.css?x",
    ] {
        let mut bad = files.clone();
        bad.insert(name.into(), hash(b"x"));
        assert!(SignedInventory::sign(&m, bad, &key).is_err(), "{name}");
    }
    for name in files.keys() {
        let mut bad = files.clone();
        bad.remove(name);
        assert!(SignedInventory::sign(&m, bad, &key).is_err());
    }
    let mut oversized = files;
    for n in 0..1023 {
        oversized.insert(format!("page{n}.html"), hash(b""));
    }
    assert!(SignedInventory::sign(&m, oversized, &key).is_err());
}

#[test]
fn inventory_is_deterministic_and_binds_the_signed_manifest() {
    let (key, m, files) = sample();
    let signed = SignedInventory::sign(&m, files.clone(), &key).unwrap();
    assert_eq!(signed, SignedInventory::sign(&m, files, &key).unwrap());
    let mut changed = m.release.clone();
    changed.name.push('!');
    assert!(
        signed
            .verify(&changed.sign(&key).unwrap(), &m.release.origin)
            .is_err()
    );
    let mut tampered = signed;
    tampered
        .inventory
        .files
        .insert("index.html".into(), hash(b"changed"));
    assert_eq!(
        tampered.verify(&m, &m.release.origin),
        Err(Invalid::Signature)
    );
}
