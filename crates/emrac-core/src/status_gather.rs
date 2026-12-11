//! Reading the facts `emrac status` shows (u31), quickly.
//!
//! Two of them need libalpm: how many packages are behind (the sync databases
//! are loaded and every installed package looked up) and the orphans (libalpm
//! works out what requires each package). On this machine that is about 200 ms
//! and 70 MiB, nearly all of the command. They only change when pacman changes
//! its databases, so they are kept, with a fingerprint of the files they were
//! read from (the sync databases, the local database), and read again only when
//! the fingerprint is not the same. A prompt that asks `emrac status --short`
//! on every line then costs a few milliseconds and no libalpm handle at all.
//!
//! Everything else the command shows (the news, the holds, the rebuilds, the
//! `.pacnew` files, the reboot, a cut-off transaction) is cheap and is read each
//! time.

use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::history::{now, History, TxStatus};
use crate::status::Facts;
use crate::PlanAction;

/// What libalpm answers for `status`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct AlpmPart {
    pub behind: usize,
    pub orphans: usize,
    pub orphan_bytes: u64,
}

#[derive(Serialize, Deserialize)]
struct Stored {
    fingerprint: String,
    part: AlpmPart,
}

/// Where pacman keeps its databases unless `pacman.conf` says otherwise.
pub fn default_db_path() -> PathBuf {
    PathBuf::from("/var/lib/pacman")
}

fn nanos(m: &std::fs::Metadata) -> i128 {
    m.mtime() as i128 * 1_000_000_000 + m.mtime_nsec() as i128
}

/// What the two answers depend on: the sync databases (name, time, size), the
/// local database directory (a package added or removed changes it) and the
/// newest `desc` in it (a changed install reason rewrites one). A few
/// milliseconds for a thousand packages; `None` when the databases cannot be read.
pub fn fingerprint(db: &Path) -> Option<String> {
    // `pacman-conf DBPath` says `/var/lib/pacman/`; the same place is the same place
    let shown = db.display().to_string();
    let shown = shown.trim_end_matches('/');
    let mut parts = vec![format!("v1 {} {}", env!("CARGO_PKG_VERSION"), shown)];
    let mut sync: Vec<(String, i128, u64)> = std::fs::read_dir(db.join("sync"))
        .ok()?
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "db"))
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            Some((
                e.file_name().to_string_lossy().into_owned(),
                nanos(&m),
                m.len(),
            ))
        })
        .collect();
    sync.sort();
    for (name, t, size) in sync {
        parts.push(format!("{name}:{t}:{size}"));
    }
    let local = db.join("local");
    parts.push(format!("local:{}", nanos(&std::fs::metadata(&local).ok()?)));
    let (mut count, mut newest) = (0usize, 0i128);
    for e in std::fs::read_dir(&local).ok()?.flatten() {
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            count += 1;
            if let Ok(m) = std::fs::metadata(e.path().join("desc")) {
                newest = newest.max(nanos(&m));
            }
        }
    }
    parts.push(format!("desc:{count}:{newest}"));
    Some(parts.join("|"))
}

fn cache_path() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join(".cache/emrac/status.json"))
}

/// The kept answers, when the databases are as they were.
pub fn cached(db: &Path) -> Option<AlpmPart> {
    cached_at(&cache_path()?, &fingerprint(db)?)
}

fn cached_at(file: &Path, fingerprint: &str) -> Option<AlpmPart> {
    let stored: Stored = serde_json::from_str(&std::fs::read_to_string(file).ok()?).ok()?;
    (stored.fingerprint == fingerprint).then_some(stored.part)
}

/// Keeps the answers for the databases as they are now. Best effort: a cache
/// that cannot be written only means the next run reads libalpm again.
pub fn store(db: &Path, part: AlpmPart) {
    if let (Some(file), Some(fp)) = (cache_path(), fingerprint(db)) {
        store_at(&file, &fp, part);
    }
}

fn store_at(file: &Path, fingerprint: &str, part: AlpmPart) {
    let stored = Stored {
        fingerprint: fingerprint.to_string(),
        part,
    };
    let Ok(text) = serde_json::to_string(&stored) else {
        return;
    };
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let tmp = file.with_extension("json.part");
    if std::fs::write(&tmp, text).is_ok() {
        let _ = std::fs::rename(&tmp, file);
    }
}

/// Age of the newest sync database in days.
pub fn db_age_days(db: &Path) -> Option<u64> {
    std::fs::read_dir(db.join("sync"))
        .ok()?
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "db"))
        .filter_map(|e| e.metadata().ok()?.modified().ok())
        .max()
        .map(|m| {
            std::time::SystemTime::now()
                .duration_since(m)
                .map(|d| d.as_secs() / 86_400)
                .unwrap_or(0)
        })
}

/// The facts without libalpm: given what libalpm says (`part`), the rest is read
/// from files emrac and the system keep.
pub fn facts(part: AlpmPart, db: &Path) -> Facts {
    let now_secs = now();
    let news = crate::arch_news::load();
    let last_upgrade = History::all().ok().and_then(|all| {
        all.iter()
            .filter(|r| r.action == PlanAction::Upgrade && r.status == TxStatus::Committed)
            .map(|r| r.timestamp)
            .max()
    });
    let seen = crate::arch_news::effective_seen(&news, last_upgrade, now_secs);
    let unread = crate::arch_news::unread(&news.items, seen);

    let (holds, holds_expired) = match crate::pins::PinStore::list() {
        Ok(all) => {
            let (active, expired) = crate::pins::partition(all, now_secs);
            (active.len(), expired.len())
        }
        Err(_) => (0, 0),
    };

    Facts {
        now: now_secs,
        behind: Some(part.behind),
        db_age_days: db_age_days(db),
        news_unread: unread.len(),
        news_critical: unread
            .iter()
            .filter(|i| crate::arch_news::is_critical(i))
            .count(),
        news_cache_days: (news.fetched_at > 0)
            .then(|| now_secs.saturating_sub(news.fetched_at) / 86_400),
        holds,
        holds_expired,
        rebuilds: crate::sources::source_policy_waiting_now(),
        orphans: part.orphans,
        orphan_bytes: part.orphan_bytes,
        pacnew: crate::sources::pacnew_count(Path::new("/etc")),
        reboot: reboot_reasons(now_secs),
        interrupted: interrupted(),
        last_upgrade,
    }
}

/// What `emrac emracfetch` shows besides what `facts` already reads: from files
/// only, each `None` when it cannot be read.
pub struct Extras {
    pub now: u64,
    pub transactions: Option<usize>,
    pub last_upgrade: Option<u64>,
    pub news_unread: Option<usize>,
    pub holds: Option<usize>,
}

pub fn extras() -> Extras {
    let now_secs = now();
    let history = History::all().ok();
    let last_upgrade = history.as_ref().and_then(|all| {
        all.iter()
            .filter(|r| r.action == PlanAction::Upgrade && r.status == TxStatus::Committed)
            .map(|r| r.timestamp)
            .max()
    });
    let news = crate::arch_news::load();
    let seen = crate::arch_news::effective_seen(&news, last_upgrade, now_secs);
    Extras {
        now: now_secs,
        transactions: history.as_ref().map(Vec::len),
        last_upgrade,
        news_unread: (news.fetched_at > 0)
            .then(|| crate::arch_news::unread(&news.items, seen).len()),
        holds: crate::pins::PinStore::list()
            .ok()
            .map(|all| crate::pins::partition(all, now_secs).0.len()),
    }
}

/// The facts when nothing needs libalpm: `None` unless the kept answers are good.
pub fn quick() -> Option<Facts> {
    let db = default_db_path();
    cached(&db).map(|part| facts(part, &db))
}

/// The kernel and the other reasons the report after an upgrade gives, with
/// nothing changed: only what the system is like now.
fn reboot_reasons(now_secs: u64) -> Vec<String> {
    let running_kernel = std::fs::read_to_string("/proc/sys/kernel/osrelease")
        .map(|t| t.trim().to_string())
        .unwrap_or_default();
    let kernel_dirs: Vec<(String, String)> = std::fs::read_dir("/usr/lib/modules")
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| {
                    let base = std::fs::read_to_string(e.path().join("pkgbase")).ok()?;
                    Some((
                        e.file_name().to_string_lossy().into_owned(),
                        base.trim().to_string(),
                    ))
                })
                .collect()
        })
        .unwrap_or_default();
    let facts = crate::upgrade_report::Facts {
        changes: Vec::new(),
        since: now_secs,
        running_kernel,
        kernel_dirs,
        services: Vec::new(),
        failed_now: Vec::new(),
        failed_before: None,
        stale_broken: Vec::new(),
        pacnew_new: 0,
    };
    crate::upgrade_report::assess(&facts, &|a, b| crate::version_is_newer(a, b)).reboot
}

/// A transaction that was cut off, said in a few words.
fn interrupted() -> Option<String> {
    match crate::journal::state() {
        Ok(crate::journal::State::Interrupted(found)) => Some(match &found.entry {
            Some(e) => format!(
                "{} of {} packages, started {} UTC",
                crate::sources::action_word_of(e.action),
                e.packages.len(),
                crate::history::format_utc(e.started)
            ),
            None => "its journal is incomplete".to_string(),
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("emrac-sg-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sync")).unwrap();
        std::fs::create_dir_all(dir.join("local/bash-5.2-1")).unwrap();
        std::fs::write(dir.join("sync/core.db"), "core").unwrap();
        std::fs::write(dir.join("local/bash-5.2-1/desc"), "%NAME%\nbash\n").unwrap();
        dir
    }

    fn part() -> AlpmPart {
        AlpmPart {
            behind: 3,
            orphans: 2,
            orphan_bytes: 1000,
        }
    }

    #[test]
    fn the_kept_answers_are_good_while_the_databases_are_as_they_were() {
        let db = scratch("same");
        let file = db.join("status.json");
        let fp = fingerprint(&db).unwrap();
        assert_eq!(cached_at(&file, &fp), None, "nothing kept yet");
        store_at(&file, &fp, part());
        assert_eq!(cached_at(&file, &fp), Some(part()));
        assert_eq!(fingerprint(&db).unwrap(), fp, "reading changes nothing");
    }

    #[test]
    fn a_new_sync_database_a_package_or_a_changed_reason_makes_them_stale() {
        let db = scratch("stale");
        let file = db.join("status.json");
        let fp = fingerprint(&db).unwrap();
        store_at(&file, &fp, part());

        // pacman -Sy: a sync database is replaced (another size)
        std::fs::write(db.join("sync/core.db"), "core, newer").unwrap();
        let after_sync = fingerprint(&db).unwrap();
        assert_ne!(after_sync, fp);
        assert_eq!(cached_at(&file, &after_sync), None);

        // pacman -S: a package directory appears
        store_at(&file, &after_sync, part());
        std::fs::create_dir_all(db.join("local/zsh-5.9-1")).unwrap();
        std::fs::write(db.join("local/zsh-5.9-1/desc"), "%NAME%\nzsh\n").unwrap();
        let after_install = fingerprint(&db).unwrap();
        assert_ne!(after_install, after_sync);

        // pacman -D --asdeps: a desc is rewritten, nothing is added or removed
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(
            db.join("local/bash-5.2-1/desc"),
            "%NAME%\nbash\n%REASON%\n1\n",
        )
        .unwrap();
        assert_ne!(fingerprint(&db).unwrap(), after_install);
    }

    #[test]
    fn a_cache_from_another_database_path_or_a_broken_file_is_not_used() {
        let db = scratch("path");
        let other = scratch("path-other");
        let file = db.join("status.json");
        store_at(&file, &fingerprint(&db).unwrap(), part());
        assert_eq!(cached_at(&file, &fingerprint(&other).unwrap()), None);
        std::fs::write(&file, "not json").unwrap();
        assert_eq!(cached_at(&file, &fingerprint(&db).unwrap()), None);
        assert_eq!(cached_at(&db.join("missing.json"), "x"), None);
    }

    #[test]
    fn a_trailing_slash_on_the_database_path_is_the_same_place() {
        let db = scratch("slash");
        let with = PathBuf::from(format!("{}/", db.display()));
        assert_eq!(fingerprint(&db), fingerprint(&with));
    }

    #[test]
    fn databases_that_cannot_be_read_have_no_fingerprint() {
        assert_eq!(fingerprint(Path::new("/nonexistent/pacman")), None);
    }

    #[test]
    fn the_age_of_the_newest_sync_database_is_read() {
        let db = scratch("age");
        assert_eq!(db_age_days(&db), Some(0));
        assert_eq!(db_age_days(Path::new("/nonexistent")), None);
    }
}
