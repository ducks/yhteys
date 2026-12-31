use crate::{
    config::*,
    delivery::{Bundle, Files, State},
    transport::LIMIT,
    write_json,
};
use anyhow::{Context, Result, ensure};
use ed25519_dalek::SigningKey;
use scraper::{Html, Selector};
use serde_json::json;
use std::{
    fs,
    io::Write,
    os::unix::fs::MetadataExt,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::Path,
    process::Command,
};
use yhteys::*;

const SECRET: &str = ".yhteys/publisher.key";
const MANIFEST: &str = ".yhteys/yhteys.json";
pub fn identity() -> Result<()> {
    let k = SigningKey::generate(&mut rand_core::OsRng);
    fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(SECRET)?
        .write_all(&k.to_bytes())?;
    println!("{}", Publisher::from_key(&k.verifying_key()).0);
    Ok(())
}
fn signing_key() -> Result<SigningKey> {
    let meta = fs::symlink_metadata(SECRET).context("run identity init")?;
    ensure!(
        meta.is_file() && meta.permissions().mode() & 0o077 == 0,
        "publisher.key must be private"
    );
    Ok(SigningKey::try_from(fs::read(SECRET)?.as_slice())?)
}
pub fn manifest(cfg: &Config) -> Result<Manifest> {
    let site = cfg.publication.as_ref().context("no publication")?;
    let k = signing_key()?;
    let release = Release {
        version: 0,
        name: site.name.clone(),
        sequence: site.sequence,
        origin: Origin {
            publisher: Publisher::from_key(&k.verifying_key()),
            publication: site.id.clone(),
        },
        entries: site
            .resources
            .iter()
            .map(|i| Entry {
                path: i.path.clone(),
                revision: i.payload.revision(),
                payload: i.payload.clone(),
            })
            .collect(),
    };
    let m = release.sign(&k)?;
    ensure!(json(&m).len() <= LIMIT as usize, "manifest exceeds 1 MiB");
    if Path::new(MANIFEST).try_exists()? {
        let old: Manifest = serde_json::from_slice(&fs::read(MANIFEST)?)?;
        old.verify(&m.release.origin)?;
        m.release.compare(&old.release)?;
    }
    write_json(MANIFEST, &m)?;
    Ok(m)
}
fn check_links(dir: &Path, file: &Path, text: &str) -> Result<()> {
    if file.extension().unwrap() == "css" {
        let lower = text.to_ascii_lowercase();
        ensure!(
            !["url", "@import", "image-set", "\\", "/*"]
                .iter()
                .any(|part| lower.contains(part)),
            "CSS imports, escapes and URL references unsupported"
        );
        return Ok(());
    }
    let doc = Html::parse_document(text);
    for el in doc.select(&Selector::parse("*").unwrap()) {
        let name = el.value().name();
        ensure!(
            !matches!(
                name,
                "base"
                    | "iframe"
                    | "script"
                    | "style"
                    | "object"
                    | "embed"
                    | "form"
                    | "svg"
                    | "video"
                    | "audio"
                    | "template"
            ),
            "unsupported sandbox element {name}"
        );
        for (a, v) in el.value().attrs() {
            ensure!(
                !a.starts_with("on")
                    && !matches!(
                        a,
                        "style"
                            | "srcset"
                            | "http-equiv"
                            | "background"
                            | "ping"
                            | "action"
                            | "formaction"
                            | "poster"
                            | "srcdoc"
                    ),
                "unsafe attribute {a}"
            );
            if matches!(a, "href" | "src") {
                if v.starts_with('#') && a == "href" {
                    continue;
                }
                ensure!(
                    path_ok(v) && file.parent().unwrap().join(v).is_file() && file.starts_with(dir),
                    "unsafe or missing relative asset"
                );
            }
        }
    }
    Ok(())
}
fn copy_tree(root: &Path, dir: &Path, out: &Path, left: &mut u64, files: &mut Files) -> Result<()> {
    for item in fs::read_dir(dir)? {
        let item = item?;
        let path = item.path();
        let rel = path.strip_prefix(root)?;
        ensure!(
            path_ok(rel.to_str().context("non UTF-8 path")?) && rel.components().count() <= 32,
            "unsafe asset path"
        );
        let dst = out.join(rel);
        *left = left.checked_sub(512).context("site exceeds budget")?;
        if item.file_type()?.is_dir() {
            fs::create_dir(&dst)?;
            copy_tree(root, &path, out, left, files)?;
        } else {
            ensure!(
                item.file_type()?.is_file()
                    && item.metadata()?.nlink() == 1
                    && matches!(
                        path.extension().and_then(|s| s.to_str()),
                        Some("html" | "css" | "png" | "jpg" | "webp" | "gif" | "ico")
                    ),
                "unsupported asset or symlink"
            );
            *left = left
                .checked_sub(item.metadata()?.len())
                .context("site exceeds budget")?;
            let data = fs::read(&path)?;
            if matches!(path.extension().unwrap().to_str(), Some("html" | "css")) {
                check_links(root, &path, std::str::from_utf8(&data)?)?;
            }
            let lower = rel.to_string_lossy().to_ascii_lowercase();
            let markers = [
                "-----begin private key",
                "private key-----",
                "authorization: bearer ",
                "aws_secret_access_key=",
                "password=",
                "api_key=",
                "access_token=",
            ];
            ensure!(
                !lower.split(['/', '.', '-', '_']).any(|s| matches!(
                    s,
                    "credentials" | "password" | "secrets" | "secret" | "token" | "key" | "private"
                )) && !markers.iter().any(|marker| data
                    .windows(marker.len())
                    .any(|w| w.eq_ignore_ascii_case(marker.as_bytes()))),
                "possible credential in site"
            );
            files.insert(rel.to_string_lossy().into_owned(), hash(&data));
            fs::write(dst, data)?;
        }
    }
    Ok(())
}
fn website_command() -> Command {
    // fdev treats WS_API_PORT (set by Berth) as --port. The target config
    // supplies the complete URL, so neither inherited selector should apply.
    let mut command = Command::new("fdev");
    command
        .env_remove("WS_API_PORT")
        .env_remove("FREENET_NODE_URL");
    command
}

fn fdev(cfg: &Config, t: &Target, dir: &Path, update: bool) -> Result<()> {
    let alias = t.key.as_deref().unwrap();
    let contract = t.contract.as_deref().unwrap();
    let list = website_command().args(["website", "list"]).output()?;
    ensure!(
        list.status.success()
            && String::from_utf8_lossy(&list.stdout)
                .lines()
                .any(|line| line.split_whitespace().eq([alias, contract])),
        "fdev website list does not match pinned alias and contract"
    );
    let op = if update { "update" } else { "publish" };
    let output = website_command()
        .args([
            "--node-url",
            &format!(
                "ws://127.0.0.1:{}/v1/contract/command?encodingProtocol=native",
                cfg.port()?
            ),
            "website",
            op,
        ])
        .arg(dir)
        .args(["--key", alias, "--timeout", "30"])
        .output()?;
    ensure!(
        output.status.success()
            && [output.stdout, output.stderr]
                .iter()
                .any(|s| String::from_utf8_lossy(s).contains(contract)),
        "fdev {op} failed or address unconfirmed, check node state before retry"
    );
    Ok(())
}
pub fn publish(cfg: &Config, name: &str, execute: bool, update: bool, retry: bool) -> Result<()> {
    let t = cfg
        .targets
        .iter()
        .find(|t| t.name == name)
        .context("unknown target")?;
    let site = cfg.publication.as_ref().context("missing publication")?;
    let mut state = State::load(name)?;
    if let Some(pending) = &state.pending {
        ensure!(
            pending.manifest.release.sequence == site.sequence,
            "verify outstanding delivery before planning a new sequence"
        );
    }
    let m = manifest(cfg)?;
    let source = Path::new(&site.source);
    ensure!(
        source.canonicalize()? == std::env::current_dir()?.join(source),
        "symlink in source"
    );
    let parent = format!(".yhteys/stage/{name}");
    crate::owned_dir(&parent)?;
    let stage = tempfile::Builder::new()
        .prefix("build-")
        .tempdir_in(parent)?;
    let dir = stage.path();
    let bytes = json(&m);
    let mut left = site
        .budget
        .checked_sub(bytes.len() as u64 + 512)
        .context("manifest exceeds budget")?;
    let mut files = Files::new();
    copy_tree(source, source, dir, &mut left, &mut files)?;
    ensure!(
        dir.join("index.html").is_file()
            && m.release
                .entries
                .iter()
                .all(|e| dir.join(&e.path).is_file()),
        "missing index.html or resource page"
    );
    fs::write(dir.join("yhteys.json"), &bytes)?;
    let inventory = if site.inventory {
        let signed = SignedInventory::sign(&m, files.clone(), &signing_key()?)?;
        let encoded = json(&signed);
        ensure!(
            encoded.len() as u64 + 512 <= left && encoded.len() as u64 <= LIMIT,
            "inventory exceeds budget"
        );
        fs::write(dir.join("inventory.json"), encoded)?;
        Some(signed)
    } else {
        None
    };
    let bundle = Bundle {
        inventory,
        manifest: m.clone(),
        files,
        contract: t.contract.clone(),
    };
    state.check(&bundle)?;
    let tracked = t.reader_port.is_some();
    ensure!(
        tracked || state.sender_port.is_none(),
        "keep reader_port on tracked target"
    );
    ensure!(
        !tracked || state.last_execution.is_none(),
        "use a new target for tracked delivery"
    );
    if tracked || site.inventory {
        for path in bundle.files.keys() {
            ensure!(
                dir.join(path).metadata()?.len() <= LIMIT,
                "reader asset exceeds 1 MiB"
            );
        }
    }
    // Dry runs produce portable signatures too. Prevent accidental same-sequence
    // forks across targets even when only a stylesheet changed.
    if let Some(signed) = &bundle.inventory {
        let checkpoint = ".yhteys/inventory.json";
        if Path::new(checkpoint).try_exists()? {
            let old: SignedInventory = serde_json::from_slice(&fs::read(checkpoint)?)?;
            ensure!(
                signed == &old || signed.inventory.sequence > old.inventory.sequence,
                "advance sequence for a changed inventory"
            );
        }
        write_json(checkpoint, signed)?;
    }
    let previous = state.previous();
    let same = previous == Some(&bundle);
    let uncertain = same && state.pending.is_some() && !state.submitted;
    ensure!(
        !retry || uncertain,
        "retry requires an identical unacknowledged bundle"
    );
    let skip = same && !uncertain && t.key.is_some();
    let dir = stage.keep();
    let action = match (t.key.is_some(), update) {
        (false, _) => "stage-only",
        (true, true) => "update",
        (true, false) => "publish",
    };
    let mut plan = json!({
        "target": name, "stage": dir, "action": action, "contract": t.contract,
        "manifest_sha256": hash(&bytes), "sequence": m.release.sequence, "dry_run": !execute
    });
    plan["preview"] = bundle.describe(previous);
    if uncertain && !retry {
        plan["preview"]["transfer"] = json!("uncertain");
    }
    if retry {
        plan["preview"]["transfer"] = json!("whole-bundle");
    }
    if tracked {
        plan["status"] = json!(if !same {
            "pending"
        } else if uncertain {
            "unconfirmed"
        } else if state.submitted {
            "submitted"
        } else {
            "verified"
        });
    }
    if execute && !skip {
        if tracked {
            ensure!(
                state.pending.is_none() || same,
                "verify outstanding delivery first"
            );
            ensure!(
                update == state.verified.is_some(),
                "use --update only after first verification"
            );
            ensure!(
                !uncertain || retry,
                "run verify-delivery first, use --retry only if needed"
            );
            state.begin(bundle, cfg.port()?, retry)?;
            state.save(name)?;
        } else {
            state.last_execution = Some(bundle);
        }
        if t.key.is_some() {
            if let Err(error) = fdev(cfg, t, &dir, update) {
                if tracked {
                    plan["status"] = json!("unconfirmed");
                }
                println!("{plan}");
                return Err(error);
            }
            if tracked {
                plan["status"] = json!("submitted");
                state.submitted = true;
                state.save(name)?;
            }
        }
        if !tracked {
            state.save(name)?;
        }
        plan["result"] = json!(if t.key.is_some() {
            "fdev accepted"
        } else {
            "staged"
        });
        write_json(
            &format!(
                ".yhteys/receipts/{name}-{}.json",
                dir.file_name().unwrap().to_string_lossy()
            ),
            &plan,
        )?;
    }
    println!("{plan}");
    Ok(())
}
