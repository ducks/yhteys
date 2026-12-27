use serde_json::{Value, json};
use yhteys::*;
const ART: &str = include_str!("../specs/v0/examples/art.json");
const LAB: &str = include_str!("../specs/v0/examples/research.json");
fn art() -> Manifest {
    serde_json::from_str(ART).unwrap()
}
#[test]
fn schema_and_roundtrip() {
    let schema: Value =
        serde_json::from_str(include_str!("../specs/v0/schema/manifest.json")).unwrap();
    let check = jsonschema::validator_for(&schema).unwrap();
    for example in [ART, LAB] {
        let mut v: Value = serde_json::from_str(example).unwrap();
        check.validate(&v).unwrap();
        let m: Manifest = serde_json::from_value(v.clone()).unwrap();
        m.verify(&m.release.origin).unwrap();
        assert_eq!(serde_json::from_slice::<Manifest>(&json(&m)).unwrap(), m);
        v["release"]["version"] = json!(1);
        assert!(!check.is_valid(&v));
        let wrong: Manifest = serde_json::from_value(v.clone()).unwrap();
        assert!(wrong.verify(&m.release.origin).is_err());
        v["release"]["version"] = json!(0);
        v["claim"] = json!("fake");
        assert!(!check.is_valid(&v));
        assert!(serde_json::from_value::<Manifest>(v).is_err());
    }
    assert!(
        serde_json::from_str::<Manifest>(
            &ART.replace("\"version\":0", "\"version\":0,\"version\":0")
        )
        .is_err()
    );
}
#[test]
fn canonical_vector() {
    let p = &art().release.entries[0].payload;
    assert_eq!(
        String::from_utf8(json(p)).unwrap(),
        r#"{"abstract_text":"An iron slip bowl with a narrow band of exposed clay.","id":"o93","kind":"object","published_at":"2026-04-12T12:00:00Z","related_to":[],"title":"Low tide"}"#
    );
    assert_eq!(
        p.revision(),
        "66f826e5613a5817abc4798471a2b56ea19c86bb7e6db64aa8d13ac863290166"
    );
    assert_eq!(json(&"ä\n\u{f}"), "\"ä\\n\\u000f\"".as_bytes());
}
#[test]
fn trust_and_tampering() {
    let mut m = art();
    let pin = m.release.origin.clone();
    let other: Manifest = serde_json::from_str(LAB).unwrap();
    let mut impostor = pin.clone();
    impostor.publisher = other.release.origin.publisher;
    assert_eq!(m.verify(&impostor), Err(Invalid::Pin));
    m.signature = "00".repeat(64);
    assert_eq!(m.verify(&pin), Err(Invalid::Signature));
    let mut m = art();
    let e = &mut m.release.entries[0];
    e.payload.title.push('!');
    assert_eq!(m.verify(&pin), Err(Invalid::Revision));
    m.release.entries[0].revision = m.release.entries[0].payload.revision();
    assert_eq!(m.verify(&pin), Err(Invalid::Signature));
    let mut m = art();
    m.release.entries[0].path = "new.html".into();
    assert_eq!(m.verify(&pin), Err(Invalid::Signature));
    assert!(Publisher("did:key:z1".into()).key().is_err());
}
#[test]
fn replay_and_conflict() {
    let r = art().release;
    let mut next = r.clone();
    next.name.push('!');
    assert_eq!(next.compare(&r), Err(Invalid::Conflict));
    next.sequence += 1;
    next.compare(&r).unwrap();
    next.compare(&next).unwrap();
    assert_eq!(r.compare(&next), Err(Invalid::Rollback));
}
#[test]
fn rejects_unsafe_paths() {
    for s in [
        "../x",
        "/x",
        "a/../x",
        "https://host",
        "%2e",
        "a\\b",
        ".env",
        "x?a=b",
        "x//y",
    ] {
        assert!(!path_ok(s))
    }
    assert!(path_ok("notes/index.html"));
}
