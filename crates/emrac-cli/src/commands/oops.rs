//! `emrac oops`: say what went wrong with the last failed command, offer the fix,
//! and run it again. The rules are in `emrac_core::oops`. See `docs/plan/r4/u11-oops.md`.

use emrac_core::oops::{self, Step};
use emrac_core::pacman_db::{self, Lock};
use emrac_core::{say, say_err, Error, Result, Voice};
use std::os::unix::process::CommandExt;

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Keeps what failed, for `emrac oops`. Not for `oops` itself or the finder.
pub(crate) fn remember(name: &str, err: &Error) {
    if matches!(name, "oops" | "find" | "emrac") {
        return;
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    oops::save(&oops::Failure::new(
        args,
        &err.to_string(),
        err.missing_names(),
        now(),
    ));
}

/// A run that worked: if it is the very command that was kept as failed, the record is stale.
pub(crate) fn succeeded() {
    if let Some(f) = oops::load() {
        let args: Vec<String> = std::env::args().skip(1).collect();
        if f.args == args {
            oops::clear();
        }
    }
}

fn shown(args: &[String]) -> String {
    format!("emrac {}", args.join(" "))
}

pub fn run(dry_run: bool) -> Result<()> {
    let Some(failure) = oops::load() else {
        say!(
            Voice::Notes,
            "nothing has failed lately, so there is nothing to fix."
        );
        return Ok(());
    };
    let first_line = failure.message.lines().next().unwrap_or("");
    say!(
        Voice::Remembers,
        "the last thing that failed: `{}`",
        shown(&failure.args)
    );
    say!(Voice::Remembers, "it said: {first_line}");
    let age = now().saturating_sub(failure.time);
    if age > oops::MAX_AGE_SECS {
        say!(
            Voice::Notes,
            "that was {} hours ago: too long to act on safely. Run it yourself if you still want it.",
            age / 3600
        );
        return Ok(());
    }

    let pool = if failure.missing.is_empty() {
        Vec::new()
    } else {
        emrac_core::suggest::package_names(failure.missing_installed)
    };
    let fixes = oops::diagnose(&failure, pacman_db::lock(), &pool);
    let Some(fix) = fixes.first() else {
        say!(
            Voice::Notes,
            "no rule matches this failure, so I won't guess. The full message was:\n{}",
            failure.message
        );
        return Ok(());
    };
    say!(Voice::Thinks, "{}.", fix.why);
    for a in &fix.advice {
        say!(Voice::Suggests, "{a}");
    }
    for other in fixes.iter().skip(1) {
        say!(Voice::Suggests, "also: {}.", other.why);
        for a in &other.advice {
            say!(Voice::Suggests, "{a}");
        }
    }
    if fix.steps.is_empty() {
        return Ok(());
    }

    let mut what = Vec::new();
    for s in &fix.steps {
        match s {
            Step::RemoveStaleLock => {
                what.push("remove the stale lock file (with sudo)".to_string())
            }
            Step::Rerun(args) => what.push(format!("run `{}` again", shown(args))),
        }
    }
    if dry_run {
        say!(Voice::Notes, "dry run: I would {}.", what.join(", then "));
        return Ok(());
    }
    if !crate::prompt::confirm(&format!("{}?", capitalise(&what.join(", then ")))) {
        say!(Voice::Notes, "okay, nothing was changed.");
        return Ok(());
    }
    for s in &fix.steps {
        match s {
            Step::RemoveStaleLock => {
                // checked again now: it may have changed since the diagnosis
                if pacman_db::lock() != Lock::Stale {
                    say_err!(Voice::Warns, "the lock is no longer stale (a pacman started, or it is gone): left alone.");
                    return Ok(());
                }
                let status = std::process::Command::new("sudo")
                    .args(["rm", "--", "/var/lib/pacman/db.lck"])
                    .status();
                if !status.is_ok_and(|s| s.success()) {
                    return Err(Error::Finder(
                        "couldn't remove the lock file; nothing else was done".into(),
                    ));
                }
                say!(Voice::Notes, "removed /var/lib/pacman/db.lck.");
            }
            Step::Rerun(args) => {
                oops::clear();
                let exe = std::env::current_exe()
                    .map_err(|e| Error::Finder(format!("couldn't find myself: {e}")))?;
                let err = std::process::Command::new(exe).args(args).exec();
                return Err(Error::Finder(format!(
                    "couldn't run `{}`: {err}",
                    shown(args)
                )));
            }
        }
    }
    oops::clear();
    Ok(())
}

fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_question_starts_with_a_capital() {
        assert_eq!(capitalise("remove it, then run"), "Remove it, then run");
        assert_eq!(capitalise(""), "");
    }
}
