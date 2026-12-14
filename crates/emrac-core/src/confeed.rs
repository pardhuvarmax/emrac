//! The signed feed of migration rules (u39): the same TOML tables `confevolve` ships, fetched
//! from beside the release index and used only when a signature by the key you trust (the same
//! `self.signing_key` as for releases) checks out. See `docs/plan/r3/u39-config-migration.md`.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::confevolve::{self, Rule, Verifier};
use crate::config::SelfConfig;
use crate::self_meta::{fetch, verify_trusted, write_atomic};
use crate::{Error, Result};

pub const TABLE: &str = "migrations.toml";
pub const SIGNATURE: &str = "migrations.toml.asc";
pub const STATE: &str = "feed.json";

fn err(msg: impl Into<String>) -> Error {
    Error::Confevolve(msg.into())
}

/// Where the feed is: beside `releases.json`.
pub fn feed_url(source: &str) -> Option<String> {
    source
        .strip_suffix("releases.json")
        .map(|base| format!("{base}{TABLE}"))
}

pub fn dir() -> Result<PathBuf> {
    let home = std::env::var("HOME").map_err(|_| Error::NoDataDir)?;
    Ok(PathBuf::from(home).join(".local/share/emrac/migrations-feed"))
}

/// What was stored the last time the feed was fetched.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stored {
    pub serial: u64,
    pub signed_by: String,
    /// Unix seconds.
    pub fetched: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Feed {
    pub rules: Vec<Rule>,
    pub verifiers: Vec<Verifier>,
    pub stored: Stored,
}

/// The feed's `serial`: it must be present and only ever go up, so an old signed feed cannot be
/// put back to hide a newer rule.
fn serial_of(text: &str) -> Result<u64> {
    let v: toml::Value = toml::from_str(text).map_err(|e| err(format!("the feed: {e}")))?;
    match v.get("serial").and_then(toml::Value::as_integer) {
        Some(n) if n > 0 => Ok(n as u64),
        _ => Err(err("the feed has no positive `serial`")),
    }
}

fn need_key(cfg: &SelfConfig) -> Result<()> {
    if cfg.signing_key.trim().is_empty() {
        return Err(err(
            "the rules feed is used only when you name a key you trust: `emrac config set self.signing_key <fingerprint>`",
        ));
    }
    Ok(())
}

fn read_state(dir: &Path) -> Option<Stored> {
    serde_json::from_slice(&fs::read(dir.join(STATE)).ok()?).ok()
}

/// Fetches the feed and keeps it when its signature is by the trusted key, every rule validates
/// and its serial is not lower than the stored one. Nothing is stored otherwise.
pub fn update_in(
    dir: &Path,
    cfg: &SelfConfig,
    now: u64,
    gnupg_home: Option<&Path>,
) -> Result<(Stored, bool)> {
    need_key(cfg)?;
    let url = feed_url(&cfg.source)
        .ok_or_else(|| err(format!("cannot tell where the feed is from {}", cfg.source)))?;
    let bytes = fetch(&url)?;
    let sig = fetch(&format!("{url}.asc"))
        .map_err(|e| err(format!("the feed has no signature, so it is not used: {e}")))?;
    let who = verify_trusted(&bytes, &sig, &cfg.signing_key, gnupg_home).map_err(|e| {
        err(format!(
            "the feed was not used: {}",
            e.to_string().replace("the index", "the feed")
        ))
    })?;
    let text = String::from_utf8(bytes.clone()).map_err(|_| err("the feed is not text"))?;
    let serial = serial_of(&text)?;
    confevolve::parse_all(&text)?;
    let before = read_state(dir);
    if let Some(b) = &before {
        if serial < b.serial {
            return Err(err(format!(
                "the feed's serial {serial} is lower than the stored {}: an older feed is not used",
                b.serial
            )));
        }
    }
    let unchanged = before.as_ref().is_some_and(|b| b.serial == serial)
        && fs::read(dir.join(TABLE)).ok().as_deref() == Some(&bytes[..]);
    fs::create_dir_all(dir).map_err(|e| err(format!("{}: {e}", dir.display())))?;
    let stored = Stored {
        serial,
        signed_by: who,
        fetched: now,
    };
    write_atomic(&dir.join(TABLE), &bytes)?;
    write_atomic(&dir.join(SIGNATURE), &sig)?;
    write_atomic(
        &dir.join(STATE),
        &serde_json::to_vec_pretty(&stored).unwrap(),
    )?;
    Ok((stored, unchanged))
}

/// The stored feed, checked again now: the signature is verified on every load, so a file
/// changed on disk after it was stored is not used. `Ok(None)`: there is none, or no key is set.
pub fn load_in(dir: &Path, cfg: &SelfConfig, gnupg_home: Option<&Path>) -> Result<Option<Feed>> {
    let Ok(bytes) = fs::read(dir.join(TABLE)) else {
        return Ok(None);
    };
    need_key(cfg)?;
    let sig = fs::read(dir.join(SIGNATURE)).map_err(|_| err("the stored feed has no signature"))?;
    let who = verify_trusted(&bytes, &sig, &cfg.signing_key, gnupg_home).map_err(|e| {
        err(format!(
            "the stored feed is not used: {}",
            e.to_string().replace("the index", "the feed")
        ))
    })?;
    let text = String::from_utf8(bytes).map_err(|_| err("the stored feed is not text"))?;
    let serial = serial_of(&text)?;
    let (rules, verifiers) = confevolve::parse_all(&text)?;
    let fetched = read_state(dir).map_or(0, |s| s.fetched);
    Ok(Some(Feed {
        rules,
        verifiers,
        stored: Stored {
            serial,
            signed_by: who,
            fetched,
        },
    }))
}

pub fn update(cfg: &SelfConfig, now: u64) -> Result<(Stored, bool)> {
    update_in(&dir()?, cfg, now, None)
}

pub fn load(cfg: &SelfConfig) -> Result<Option<Feed>> {
    load_in(&dir()?, cfg, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("emrac-feed-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn the_feed_sits_beside_the_release_index() {
        assert_eq!(
            feed_url("https://x.github.io/emrac/releases.json").as_deref(),
            Some("https://x.github.io/emrac/migrations.toml")
        );
        assert_eq!(
            feed_url("file:///tmp/p/releases.json").as_deref(),
            Some("file:///tmp/p/migrations.toml")
        );
        assert_eq!(feed_url("https://x/other.json"), None);
    }

    #[test]
    fn the_serial_must_be_there_and_positive() {
        assert_eq!(serial_of("serial = 3\n").unwrap(), 3);
        for bad in [
            "",
            "serial = 0\n",
            "serial = -1\n",
            "serial = \"3\"\n",
            "x = [",
        ] {
            assert!(serial_of(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn without_a_trusted_key_nothing_is_fetched_or_used() {
        let cfg = SelfConfig::default();
        let d = scratch("nokey");
        let e = update_in(&d, &cfg, 1, None).unwrap_err().to_string();
        assert!(e.contains("signing_key"), "{e}");
        assert!(
            load_in(&d, &cfg, None).unwrap().is_none(),
            "nothing stored: no feed"
        );
        fs::write(d.join(TABLE), "serial = 1\n").unwrap();
        assert!(
            load_in(&d, &cfg, None).is_err(),
            "a stored file is not used without a key"
        );
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_signed_feed_is_used_and_a_tampered_old_foreign_or_unsigned_one_is_not() {
        let root = scratch("gpg");
        let home = root.join("gnupg");
        fs::create_dir_all(&home).unwrap();
        let gpg = |args: &[&str], cwd: &Path| {
            Command::new("gpg")
                .arg("--homedir")
                .arg(&home)
                .args([
                    "--batch",
                    "--yes",
                    "--pinentry-mode",
                    "loopback",
                    "--passphrase",
                    "",
                ])
                .args(args)
                .current_dir(cwd)
                .output()
        };
        let Ok(made) = gpg(
            &[
                "--quick-gen-key",
                "t <t@example.org>",
                "default",
                "default",
                "never",
            ],
            &root,
        ) else {
            return; // no gpg here
        };
        assert!(
            made.status.success(),
            "{}",
            String::from_utf8_lossy(&made.stderr)
        );
        let listing = String::from_utf8(
            gpg(&["--list-keys", "--with-colons"], &root)
                .unwrap()
                .stdout,
        )
        .unwrap();
        let fpr = listing
            .lines()
            .find(|l| l.starts_with("fpr:"))
            .and_then(|l| l.split(':').nth(9))
            .unwrap()
            .to_string();

        let publish = root.join("site");
        fs::create_dir_all(&publish).unwrap();
        let sign = |text: &str| {
            fs::write(publish.join(TABLE), text).unwrap();
            let _ = fs::remove_file(publish.join(SIGNATURE));
            assert!(gpg(
                &["--armor", "--detach-sign", "-o", SIGNATURE, TABLE],
                &publish
            )
            .unwrap()
            .status
            .success());
        };
        let table = |serial: u64, key: &str| {
            format!("serial = {serial}\n[[rule]]\npackage = \"foo\"\nsince = \"1.0\"\nfiles = [\"~/.config/foo.conf\"]\nkey = \"{key}\"\nkind = \"removed\"\nnote = \"n\"\n")
        };
        let cfg = SelfConfig {
            source: format!("file://{}/releases.json", publish.display()),
            signing_key: fpr.clone(),
            ..SelfConfig::default()
        };
        let store = root.join("store");

        // a good feed is stored and loads
        sign(&table(5, "old"));
        let (stored, unchanged) = update_in(&store, &cfg, 100, Some(&home)).unwrap();
        assert_eq!((stored.serial, unchanged), (5, false));
        assert!(stored.signed_by.ends_with(&fpr[fpr.len() - 16..]) || stored.signed_by == fpr);
        let feed = load_in(&store, &cfg, Some(&home)).unwrap().unwrap();
        assert_eq!(feed.rules.len(), 1);
        assert_eq!(feed.rules[0].key, "old");
        assert!(
            update_in(&store, &cfg, 200, Some(&home)).unwrap().1,
            "the same feed again is unchanged"
        );

        // a newer serial replaces it; an older signed feed is refused and the stored one stays
        sign(&table(6, "newer"));
        assert_eq!(
            update_in(&store, &cfg, 300, Some(&home)).unwrap().0.serial,
            6
        );
        sign(&table(4, "replayed"));
        let e = update_in(&store, &cfg, 400, Some(&home))
            .unwrap_err()
            .to_string();
        assert!(e.contains("lower than the stored"), "{e}");
        assert_eq!(
            load_in(&store, &cfg, Some(&home)).unwrap().unwrap().rules[0].key,
            "newer"
        );

        // a feed with a rule that does not validate is not stored, signed or not
        sign("serial = 9\n[[rule]]\npackage = \"foo\"\nsince = \"1\"\nfiles = [\"../x\"]\nkey = \"k\"\nkind = \"removed\"\n");
        assert!(update_in(&store, &cfg, 500, Some(&home)).is_err());
        assert_eq!(
            load_in(&store, &cfg, Some(&home))
                .unwrap()
                .unwrap()
                .stored
                .serial,
            6
        );

        // a feed changed after it was signed is refused
        sign(&table(7, "fine"));
        let mut changed = fs::read_to_string(publish.join(TABLE)).unwrap();
        changed.push_str("# added by someone else\n");
        fs::write(publish.join(TABLE), changed).unwrap();
        assert!(
            update_in(&store, &cfg, 600, Some(&home)).is_err(),
            "tampered in transit"
        );

        // a feed with no signature is refused
        fs::remove_file(publish.join(SIGNATURE)).unwrap();
        let e = update_in(&store, &cfg, 700, Some(&home))
            .unwrap_err()
            .to_string();
        assert!(e.contains("no signature"), "{e}");

        // a signature by another key is refused
        sign(&table(8, "x"));
        let mut other = cfg.clone();
        other.signing_key = "0123456789ABCDEF0123456789ABCDEF01234567".into();
        assert!(update_in(&store, &other, 800, Some(&home)).is_err());

        // the stored file changed on disk is not used on the next load
        fs::write(store.join(TABLE), table(6, "planted")).unwrap();
        let e = load_in(&store, &cfg, Some(&home)).unwrap_err().to_string();
        assert!(e.contains("not used"), "{e}");
        crate::self_meta::testgpg::stop_agents_under(&root);
        let _ = fs::remove_dir_all(&root);
    }
}
