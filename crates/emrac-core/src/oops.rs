//! What failed last, and what to do about it: `emrac oops`. See `docs/plan/r4/u11-oops.md`.
//!
//! The rules are a pure function of the record, the state of pacman's lock and the package names;
//! only two things are ever done for the person (remove a lock verified stale, run the command again).

use crate::pacman_db::Lock;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// A record older than this is shown but not acted on.
pub const MAX_AGE_SECS: u64 = 24 * 3600;
const MESSAGE_CAP: usize = 4000;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Failure {
    /// the arguments as typed, without the program name
    pub args: Vec<String>,
    pub message: String,
    /// package names the error said were not found
    pub missing: Vec<String>,
    /// looked for among the installed packages (otherwise among the repositories)
    pub missing_installed: bool,
    pub time: u64,
}

impl Failure {
    pub fn new(
        args: Vec<String>,
        message: &str,
        missing: Option<(Vec<String>, bool)>,
        time: u64,
    ) -> Failure {
        let mut message = message.to_string();
        if message.len() > MESSAGE_CAP {
            let mut cut = MESSAGE_CAP;
            while !message.is_char_boundary(cut) {
                cut -= 1;
            }
            message.truncate(cut);
        }
        let (missing, missing_installed) = missing.unwrap_or_default();
        Failure {
            args,
            message,
            missing,
            missing_installed,
            time,
        }
    }
}

fn path() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join(".local/share/emrac/last-failure.json"))
}

pub fn save(f: &Failure) {
    let Some(p) = path() else { return };
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(text) = serde_json::to_string(f) {
        let _ = std::fs::write(p, text);
    }
}

pub fn load() -> Option<Failure> {
    serde_json::from_str(&std::fs::read_to_string(path()?).ok()?).ok()
}

pub fn clear() {
    if let Some(p) = path() {
        let _ = std::fs::remove_file(p);
    }
}

/// One thing `oops` may do, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// remove `/var/lib/pacman/db.lck` (re-checked as stale at the moment it is done)
    RemoveStaleLock,
    /// run the command again with these arguments
    Rerun(Vec<String>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fix {
    /// what went wrong, in words
    pub why: String,
    /// shown, never run
    pub advice: Vec<String>,
    pub steps: Vec<Step>,
}

/// The arguments to run again: approvals given for the failed run (`--yes`, `--expect-plan`) are
/// dropped, so the command asks again against the world as it is now.
pub fn rerun_args(args: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut skip_value = false;
    for a in args {
        if skip_value {
            skip_value = false;
            continue;
        }
        match a.as_str() {
            "-y" | "--yes" => {}
            "--expect-plan" => skip_value = true,
            s if s.starts_with("--expect-plan=") => {}
            _ => out.push(a.clone()),
        }
    }
    out
}

fn has_any(text: &str, needles: &[&str]) -> bool {
    let t = text.to_lowercase();
    needles.iter().any(|n| t.contains(n))
}

/// What to offer for this failure. `names` is the pool `missing` is matched against (empty if unknown).
pub fn diagnose(f: &Failure, lock: Lock, names: &[String]) -> Vec<Fix> {
    let mut fixes = Vec::new();
    let again = rerun_args(&f.args);

    if has_any(
        &f.message,
        &[
            "unable to lock database",
            "could not lock database",
            "db.lck",
        ],
    ) {
        fixes.push(match lock {
            Lock::Stale => Fix {
                why: "pacman's lock file /var/lib/pacman/db.lck is left over and no pacman is running".into(),
                advice: Vec::new(),
                steps: vec![Step::RemoveStaleLock, Step::Rerun(again.clone())],
            },
            Lock::Held => Fix {
                why: "another pacman is running, so the lock is rightly held".into(),
                advice: vec!["wait for it to finish, then run the command again (`emrac oops` will do that)".into()],
                steps: Vec::new(),
            },
            Lock::Absent => Fix {
                why: "pacman's lock was in the way, but it is gone now".into(),
                advice: Vec::new(),
                steps: vec![Step::Rerun(again.clone())],
            },
        });
    }

    if let Some(word) = f.missing.first() {
        let found = crate::suggest::closest(word, names.iter().map(String::as_str), 1);
        if let Some(better) = found.first() {
            let mut next = again.clone();
            if let Some(at) = next.iter().position(|a| a == word) {
                next[at] = better.clone();
                fixes.push(Fix {
                    why: format!("'{word}' is not a package, but '{better}' is"),
                    advice: Vec::new(),
                    steps: vec![Step::Rerun(next)],
                });
            }
        }
    }

    if has_any(
        &f.message,
        &[
            "failed retrieving file",
            "error: 404",
            "returned error: 404",
            "could not resolve host",
            "timed out",
            "connection refused",
        ],
    ) {
        fixes.push(Fix {
            why: "a mirror or the network did not answer".into(),
            advice: vec![
                "if it keeps happening, `emrac mirrors` shows which mirrors answer and how fast"
                    .into(),
            ],
            steps: vec![Step::Rerun(again.clone())],
        });
    }

    if has_any(
        &f.message,
        &[
            "pgp signature",
            "unknown trust",
            "keyring",
            "marginal trust",
            "invalid or corrupted package",
        ],
    ) {
        fixes.push(Fix {
            why: "a package's signature could not be trusted: the signing keys on this machine are out of date or incomplete".into(),
            advice: vec![
                "`emrac doctor` checks the keyring; nothing here changes keys for you".into(),
                "the usual cause is an old `archlinux-keyring`: update that package first, then run the command again".into(),
            ],
            steps: Vec::new(),
        });
    }
    fixes
}

#[cfg(test)]
mod tests {
    use super::*;

    fn failure(args: &[&str], message: &str) -> Failure {
        Failure::new(
            args.iter().map(|s| s.to_string()).collect(),
            message,
            None,
            0,
        )
    }

    #[test]
    fn approvals_are_dropped_from_the_rerun() {
        let a: Vec<String> = [
            "install",
            "-y",
            "x",
            "--expect-plan",
            "abc",
            "--offline",
            "--yes",
            "--expect-plan=zz",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(rerun_args(&a), vec!["install", "x", "--offline"]);
    }

    #[test]
    fn a_stale_lock_is_removed_then_the_command_runs_again() {
        let f = failure(
            &["upgrade", "--yes"],
            "error: failed to init transaction (unable to lock database)",
        );
        let fixes = diagnose(&f, Lock::Stale, &[]);
        assert_eq!(fixes.len(), 1);
        assert_eq!(
            fixes[0].steps,
            vec![Step::RemoveStaleLock, Step::Rerun(vec!["upgrade".into()])]
        );
    }

    #[test]
    fn a_held_lock_offers_waiting_and_nothing_to_run() {
        let f = failure(&["upgrade"], "unable to lock database");
        let fixes = diagnose(&f, Lock::Held, &[]);
        assert!(fixes[0].steps.is_empty());
        assert!(!fixes[0].advice.is_empty());
        let gone = diagnose(&f, Lock::Absent, &[]);
        assert_eq!(gone[0].steps, vec![Step::Rerun(vec!["upgrade".into()])]);
    }

    #[test]
    fn a_missing_package_is_run_again_with_the_nearest_name() {
        let mut f = failure(
            &["install", "ripgrpe", "--dry-run"],
            "couldn't find 'ripgrpe'",
        );
        f.missing = vec!["ripgrpe".into()];
        let names = vec!["ripgrep".to_string(), "vim".to_string()];
        let fixes = diagnose(&f, Lock::Absent, &names);
        assert_eq!(
            fixes[0].steps,
            vec![Step::Rerun(vec![
                "install".into(),
                "ripgrep".into(),
                "--dry-run".into()
            ])]
        );
        // nothing near: nothing offered
        assert!(diagnose(&f, Lock::Absent, &["zzzz".to_string()]).is_empty());
    }

    #[test]
    fn a_dead_mirror_is_run_again_and_a_bad_signature_is_only_advice() {
        let f = failure(&["upgrade"], "error: failed retrieving file 'core.db' from mirror: The requested URL returned error: 404");
        let fixes = diagnose(&f, Lock::Absent, &[]);
        assert!(matches!(fixes[0].steps.as_slice(), [Step::Rerun(_)]));
        let g = failure(&["install", "x"], ":: File /var/cache/pacman/pkg/x.pkg.tar.zst is corrupted (invalid or corrupted package (PGP signature)).");
        let fixes = diagnose(&g, Lock::Absent, &[]);
        assert!(
            fixes[0].steps.is_empty(),
            "a signature problem changes nothing by itself"
        );
        assert!(fixes[0].advice.iter().any(|a| a.contains("doctor")));
    }

    #[test]
    fn no_rule_no_fix() {
        assert!(diagnose(&failure(&["upgrade"], "disk full"), Lock::Absent, &[]).is_empty());
    }

    #[test]
    fn a_long_message_is_cut_on_a_character_boundary() {
        let f = failure(&["x"], &"é".repeat(5000));
        assert!(f.message.len() <= MESSAGE_CAP);
        assert!(f.message.chars().all(|c| c == 'é'));
    }
}
