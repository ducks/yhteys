mod config;
mod delivery;
mod feed;
mod publish;
mod snapshot;
mod transport;
use anyhow::{Context, Result, ensure};
use clap::{Parser, Subcommand};
use config::*;
use snapshot::Cache;
use std::{
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
    time::SystemTime,
};
use yhteys::*;

#[derive(Parser)]
#[command(
    version,
    about = "Build signed static publications and offline collections"
)]
struct Cli {
    #[command(subcommand)]
    command: Cmd,
}
#[derive(Subcommand)]
enum Cmd {
    Init,
    /// Follow pinned sources, verify content and build a static feed.
    #[command(subcommand)]
    Feed(feed::Command),
    /// Verify a retrieved inventory and its assets without a workspace.
    VerifyInventory {
        dir: PathBuf,
        #[arg(long)]
        publisher: String,
        #[arg(long)]
        publication: String,
    },
    #[command(name = "config")]
    ConfigCheck {
        #[arg(value_parser=["check"])]
        action: String,
    },
    Identity {
        #[arg(value_parser=["init"])]
        action: String,
    },
    #[command(subcommand)]
    Manifest(ManifestCmd),
    /// Stage locally. Only --execute can invoke fdev.
    Publish {
        #[arg(long)]
        target: String,
        #[arg(long, conflicts_with = "execute", required_unless_present = "execute")]
        dry_run: bool,
        #[arg(long)]
        execute: bool,
        #[arg(long)]
        update: bool,
        /// Resubmit an identical unacknowledged bundle after checking the reader.
        #[arg(long, requires = "execute")]
        retry: bool,
    },
    /// Check the last attempted delivery through the configured reader peer.
    VerifyDelivery {
        #[arg(long)]
        target: String,
    },
    Sync,
    /// Fetch and resolve by full identity in peer order.
    Resolve {
        publisher: String,
        publication: String,
        id: String,
    },
    Collections {
        #[arg(value_parser=["build"])]
        action: String,
        #[arg(long, required = true)]
        offline: bool,
        #[arg(long)]
        allow_stale: bool,
        #[arg(long)]
        locked: bool,
    },
    Doctor,
}
#[derive(Subcommand)]
enum ManifestCmd {
    Build,
    Verify {
        path: PathBuf,
        #[arg(long)]
        publisher: String,
        #[arg(long)]
        publication: String,
    },
}
fn owned_dir(path: impl AsRef<Path>) -> Result<()> {
    let mut dir = PathBuf::new();
    for part in path.as_ref().components() {
        dir.push(part);
        match fs::create_dir(&dir) {
            Ok(()) => (),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                ensure!(
                    fs::symlink_metadata(&dir)?.is_dir(),
                    "unsafe generated directory"
                );
            }
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}
fn write_json(path: &str, value: &impl serde::Serialize) -> Result<()> {
    write_bytes(path, &json(value))
}
fn write_bytes(path: &str, data: &[u8]) -> Result<()> {
    let dir = Path::new(path).parent().unwrap();
    owned_dir(dir)?;
    let mut temp = tempfile::NamedTempFile::new_in(dir)?;
    temp.write_all(data)?;
    temp.as_file().sync_all()?;
    temp.persist(path)?;
    File::open(dir)?.sync_all()?;
    Ok(())
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn main() -> Result<()> {
    let cmd = Cli::parse().command;
    match cmd {
        Cmd::VerifyInventory {
            dir,
            publisher,
            publication,
        } => {
            return feed::verify_dir(
                &dir,
                Origin {
                    publisher: Publisher(publisher),
                    publication: Publication(publication),
                },
            );
        }
        Cmd::Init => {
            return Ok(File::create_new("yhteys.toml")?
                .write_all(include_bytes!("../examples/art/yhteys.toml"))?);
        }
        Cmd::Manifest(ManifestCmd::Verify {
            path,
            publisher,
            publication,
        }) => {
            let m: Manifest = serde_json::from_slice(&transport::bounded(File::open(path)?)?)?;
            m.verify(&Origin {
                publisher: Publisher(publisher),
                publication: Publication(publication),
            })?;
            println!("verified sequence {}", m.release.sequence);
            return Ok(());
        }
        _ => (),
    }
    owned_dir(".yhteys")?;
    let guard = File::options()
        .create(true)
        .append(true)
        .open(".yhteys/write.lock")?;
    guard.lock()?;
    if matches!(cmd, Cmd::Identity { .. }) {
        return publish::identity();
    }
    let cfg = Config::load()?;
    match cmd {
        Cmd::Feed(command) => feed::run(&cfg, command)?,
        Cmd::ConfigCheck { .. } => println!("valid"),
        Cmd::Doctor => {
            for tool in ["freenet", "fdev"] {
                let output = std::process::Command::new(tool).arg("--version").output();
                println!(
                    "{tool} {}",
                    output
                        .ok()
                        .filter(|o| o.status.success())
                        .and_then(|o| String::from_utf8(o.stdout).ok())
                        .unwrap_or_else(|| "missing, see docs/freenet.md".into())
                        .trim()
                );
            }
            println!(
                "local gateway port {:?}, {} peers",
                cfg.gateway_port,
                cfg.peers.len()
            );
            for p in cfg.peers {
                println!("{} {:?}", p.name, p.endpoint);
            }
        }
        Cmd::Manifest(ManifestCmd::Build) => {
            println!("{}", serde_json::to_string(&publish::manifest(&cfg)?)?)
        }
        Cmd::VerifyDelivery { target } => delivery::verify(&cfg, &target)?,
        Cmd::Publish {
            target,
            execute,
            update,
            retry,
            ..
        } => publish::publish(&cfg, &target, execute, update, retry)?,
        Cmd::Collections {
            locked,
            allow_stale,
            ..
        } => Cache::read()?.build(&cfg, allow_stale, locked)?,
        Cmd::Sync | Cmd::Resolve { .. } => {
            let mut cache = Cache::read()?;
            ensure!(!cfg.peers.is_empty(), "no allowlisted peers");
            let all = cache.sync(&cfg, &cfg, now)?;
            cache.save()?;
            if let Cmd::Resolve {
                publisher,
                publication,
                id,
            } = cmd
            {
                let origin = Origin {
                    publisher: Publisher(publisher),
                    publication: Publication(publication),
                };
                println!(
                    "{}",
                    cache
                        .resolve(
                            &cfg,
                            &Reference {
                                origin,
                                id: Resource(id)
                            }
                        )
                        .context("resolution failed")?
                );
            } else {
                ensure!(all, "incomplete sync, verified results saved")
            }
        }
        _ => unreachable!(),
    }
    Ok(())
}
