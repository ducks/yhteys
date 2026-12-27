use serde_json::Value;
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::Path,
    process::{Command, Output, Stdio},
};
const BIN: &str = env!("CARGO_BIN_EXE_yhteys");
fn run(dir: &Path, args: &str, code: i32) -> Output {
    let output = Command::new(BIN)
        .args(args.split_whitespace())
        .current_dir(dir)
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(code),
        "{args}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    output
}
fn init() -> tempfile::TempDir {
    let t = tempfile::tempdir().unwrap();
    run(t.path(), "init", 0);
    run(t.path(), "identity init", 0);
    fs::create_dir(t.path().join("site")).unwrap();
    fs::write(t.path().join("site/index.html"), "Hello").unwrap();
    t
}
#[test]
fn private_key_no_overwrite_and_dry_run() {
    let t = init();
    let d = t.path();
    let key = d.join(".yhteys/publisher.key");
    let secret = fs::read(&key).unwrap();
    assert_eq!(
        fs::metadata(&key).unwrap().permissions().mode() & 0o777,
        0o600
    );
    run(d, "identity init", 1);
    assert_eq!(secret, fs::read(key).unwrap());
    run(d, "init", 1);
    run(d, "config check", 0);
    run(d, "doctor", 0);
    run(d, "publish --target web", 2);
    run(d, "collections build", 2);
    let plan: Value =
        serde_json::from_slice(&run(d, "publish --target web --dry-run", 0).stdout).unwrap();
    let stage = d.join(plan["stage"].as_str().unwrap());
    assert!(plan["dry_run"].as_bool().unwrap());
    assert!(!d.join(".yhteys/receipts").exists());
    assert_eq!(fs::read_dir(&stage).unwrap().count(), 2);
    let m = fs::read_to_string(stage.join("yhteys.json")).unwrap();
    assert!(!m.contains(&hex::encode(secret)) && !m.contains("127.0.0.1"));
    let p = serde_json::from_str::<Value>(&m).unwrap()["release"]["origin"]["publisher"]
        .as_str()
        .unwrap()
        .to_owned();
    run(
        d,
        &format!("manifest verify .yhteys/yhteys.json --publisher {p} --publication a17"),
        0,
    );
    run(d, "publish --target web --execute", 0);
    assert_eq!(fs::read_dir(d.join(".yhteys/receipts")).unwrap().count(), 1);
    assert_eq!(fs::read_dir(d.join("site")).unwrap().count(), 1);
}
#[test]
fn stage_rejects_unsafe_assets_and_oversize() {
    let t = init();
    let d = t.path();
    for html in [
        "<a href='/x'>",
        "<img src='../x'>",
        "<a href='javascript:alert(1)'>",
        "<a href='missing.html'>",
        "<script>alert(1)</script>",
        "<img src='https://x'>",
        "<p onclick='bad()'>",
    ] {
        fs::write(d.join("site/index.html"), html).unwrap();
        run(d, "publish --target web --dry-run", 1);
    }
    fs::write(d.join("site/index.html"), "x".repeat(500000)).unwrap();
    run(d, "publish --target web --dry-run", 1);
    fs::write(d.join("site/index.html"), "ok").unwrap();
    symlink("../.yhteys/publisher.key", d.join("site/photo.png")).unwrap();
    run(d, "publish --target web --dry-run", 1);
}
#[test]
fn concurrent_sync_and_no_aggregate_export() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    fs::write(
        d.join("yhteys.toml"),
        include_str!("../examples/aggregator/yhteys.toml")
            .replace("gateway_port = 7509", "gateway_port = 1"),
    )
    .unwrap();
    // Only the closed loopback port is allowed in this test.
    run(d, "config check", 0);
    let children: Vec<_> = (0..4)
        .map(|_| {
            Command::new(BIN)
                .arg("sync")
                .current_dir(d)
                .stderr(Stdio::null())
                .spawn()
                .unwrap()
        })
        .collect();
    for mut child in children {
        assert_eq!(child.wait().unwrap().code(), Some(1))
    }
    let cache: Value =
        serde_json::from_slice(&fs::read(d.join(".yhteys/cache.json")).unwrap()).unwrap();
    assert_eq!(cache["heads"], serde_json::json!({}));
    run(d, "manifest build", 1);
    run(d, "collections build --offline", 1);
}

#[test]
fn native_plan_never_launches_fdev() {
    let t = init();
    let d = t.path();
    let file = d.join("yhteys.toml");
    fs::write(&file,format!("gateway_port = 7509\n{}\n[[targets]]\nname='test'\nkey='testonly'\ncontract='11111111111111111111111111111112'\n",fs::read_to_string(&file).unwrap())).unwrap();
    fs::write(d.join("fdev"), "#!/bin/sh\necho invoked > marker\nexit 1\n").unwrap();
    fs::set_permissions(d.join("fdev"), fs::Permissions::from_mode(0o700)).unwrap();
    for execute in [false, true] {
        let output = Command::new(BIN)
            .args([
                "publish",
                "--target",
                "test",
                if execute { "--execute" } else { "--dry-run" },
            ])
            .env("PATH", d)
            .current_dir(d)
            .output()
            .unwrap();
        assert_eq!(output.status.success(), !execute);
        assert_eq!(d.join("marker").exists(), execute);
        assert!(!d.join(".yhteys/receipts").exists());
    }
}

#[test]
fn configured_gateway_overrides_inherited_fdev_endpoint() {
    let t = init();
    let d = t.path();
    let file = d.join("yhteys.toml");
    let contract = "11111111111111111111111111111112";
    let site = fs::read_to_string(&file).unwrap();
    fs::write(file, format!("gateway_port = 7501\n{site}\n[[targets]]\nname='native'\nkey='testonly'\ncontract='{contract}'\n")).unwrap();
    // Fake fdev records only non-secret arguments, never opens a socket.
    let script = r#"#!/bin/sh
set -eu
test -z "${WS_API_PORT-}" && test -z "${FREENET_NODE_URL-}" || exit 1
if test "$1" = website && test "$2" = list; then
    echo 'testonly CONTRACT'
    exit 0
fi
test "$1" = --node-url
test "$2" = 'ws://127.0.0.1:7501/v1/contract/command?encodingProtocol=native'
echo CONTRACT
"#;
    let tool = d.join("fdev");
    fs::write(&tool, script.replace("CONTRACT", contract)).unwrap();
    fs::set_permissions(tool, fs::Permissions::from_mode(0o700)).unwrap();
    let output = Command::new(BIN)
        .args(["publish", "--target", "native", "--execute"])
        .env("PATH", d)
        .env("WS_API_PORT", "7503")
        .env("FREENET_NODE_URL", "ws://127.0.0.1:7502")
        .current_dir(d)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(fs::read_dir(d.join(".yhteys/receipts")).unwrap().count(), 1);
}
