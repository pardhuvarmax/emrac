//! `emrac status` (u27): what needs your attention, in a few lines, from what
//! emrac and pacman already keep. Nothing here reads the network or needs root.
//!
//! This module only turns facts into rows and a one-line form; the facts are
//! read by `Sources::status_facts`.

use serde::Serialize;

/// A database older than this makes the "behind" number a number of the past.
const STALE_DB_DAYS: u64 = 7;
/// A news cache older than this is said to be old.
const OLD_NEWS_DAYS: u64 = 2;

#[derive(Debug, Clone)]
pub struct Facts {
    pub now: u64,
    /// Packages `pacman -Su` would upgrade against the databases as they are;
    /// `None`: that could not be asked.
    pub behind: Option<usize>,
    /// Age of the newest sync database in days; `None`: there is none.
    pub db_age_days: Option<u64>,
    pub news_unread: usize,
    pub news_critical: usize,
    /// How old the cached news is, in days; `None`: there is no cache.
    pub news_cache_days: Option<u64>,
    pub holds: usize,
    pub holds_expired: usize,
    /// Source-build policies with a rebuild waiting; `Err`: why the record cannot be read.
    pub rebuilds: Result<Vec<String>, String>,
    pub orphans: usize,
    pub orphan_bytes: u64,
    pub pacnew: usize,
    /// Why a reboot is advised, the first reason (empty: not needed).
    pub reboot: Vec<String>,
    /// A transaction that was cut off, said in a few words.
    pub interrupted: Option<String>,
    /// When the last committed upgrade ran (unix seconds).
    pub last_upgrade: Option<u64>,
}

impl Default for Facts {
    fn default() -> Self {
        Facts {
            now: 0,
            behind: Some(0),
            db_age_days: None,
            news_unread: 0,
            news_critical: 0,
            news_cache_days: None,
            holds: 0,
            holds_expired: 0,
            rebuilds: Ok(Vec::new()),
            orphans: 0,
            orphan_bytes: 0,
            pacnew: 0,
            reboot: Vec::new(),
            interrupted: None,
            last_upgrade: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Row {
    /// `packages`, `news`, `held`, `source`, `orphans`, `.pacnew`, `reboot`,
    /// `interrupted`, `last upgrade`.
    pub key: &'static str,
    pub text: String,
    /// It needs looking at (what is fine is left out unless `--all`).
    pub attention: bool,
    /// More than attention: critical news, a cut-off transaction, an unreadable record.
    pub urgent: bool,
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// `2 days ago`, `today`, `1 day ago`.
pub fn days_ago(days: u64) -> String {
    match days {
        0 => "today".into(),
        1 => "1 day ago".into(),
        n => format!("{n} days ago"),
    }
}

fn synced(days: u64) -> String {
    match days {
        0 => "synced today".into(),
        1 => "synced 1 day ago".into(),
        n => format!("synced {n} days ago"),
    }
}

/// Every row, in a fixed order, fine or not.
pub fn rows(f: &Facts, human: &dyn Fn(u64) -> String, date: &dyn Fn(u64) -> String) -> Vec<Row> {
    let mut out = Vec::new();

    // packages
    let (text, attention) = match (f.behind, f.db_age_days) {
        (None, _) => (
            "could not be asked (pacman's databases could not be read)".to_string(),
            true,
        ),
        (Some(n), age) => {
            let old = age.is_some_and(|d| d > STALE_DB_DAYS);
            let how = match age {
                Some(d) => format!(
                    " ({}{})",
                    synced(d),
                    if old {
                        ", so this is a count from the past"
                    } else {
                        ""
                    }
                ),
                None => " (no databases are synced yet)".to_string(),
            };
            if n == 0 {
                (format!("none behind{how}"), old)
            } else {
                (format!("{n} behind{how}"), true)
            }
        }
    };
    out.push(row("packages", text, attention, false));

    // news
    let cache = match f.news_cache_days {
        None => " (no news has been fetched yet: `emrac news`)".to_string(),
        Some(d) if d > OLD_NEWS_DAYS => format!(" (last fetched {})", days_ago(d)),
        Some(_) => String::new(),
    };
    let news = if f.news_unread == 0 {
        format!("nothing unread{cache}")
    } else if f.news_critical > 0 {
        format!(
            "{} unread, {} critical{cache}",
            f.news_unread, f.news_critical
        )
    } else {
        format!("{} unread{cache}", f.news_unread)
    };
    out.push(row("news", news, f.news_unread > 0, f.news_critical > 0));

    // held
    let held = if f.holds == 0 {
        "none".to_string()
    } else if f.holds_expired > 0 {
        format!(
            "{} ({} run out)",
            plural(f.holds, "package", "packages"),
            f.holds_expired
        )
    } else {
        plural(f.holds, "package", "packages")
    };
    out.push(row("held", held, f.holds > 0, false));

    // source
    let (source, attn, urgent) = match &f.rebuilds {
        Ok(v) if v.is_empty() => ("no rebuild waiting".to_string(), false, false),
        Ok(v) => (
            format!(
                "{} waiting: {}",
                plural(v.len(), "rebuild", "rebuilds"),
                v.join(", ")
            ),
            true,
            false,
        ),
        Err(why) => (format!("the record cannot be read ({why})"), true, true),
    };
    out.push(row("source", source, attn, urgent));

    // orphans
    let orphans = if f.orphans == 0 {
        "none".to_string()
    } else {
        format!("{} ({})", f.orphans, human(f.orphan_bytes))
    };
    out.push(row("orphans", orphans, f.orphans > 0, false));

    // .pacnew
    let pacnew = if f.pacnew == 0 {
        "none".to_string()
    } else {
        format!("{} in /etc", plural(f.pacnew, "file", "files"))
    };
    out.push(row(".pacnew", pacnew, f.pacnew > 0, false));

    // reboot
    let reboot = match f.reboot.first() {
        Some(why) => why.clone(),
        None => "not advised".to_string(),
    };
    out.push(row("reboot", reboot, !f.reboot.is_empty(), false));

    // a transaction that was cut off
    if let Some(what) = &f.interrupted {
        out.push(row(
            "interrupted",
            format!("a transaction was cut off: {what} (`emrac doctor` says what to do)"),
            true,
            true,
        ));
    }

    // last upgrade: context, never attention
    let last = match f.last_upgrade {
        Some(t) => format!(
            "{} ({})",
            date(t),
            days_ago(f.now.saturating_sub(t) / 86_400)
        ),
        None => "none recorded".to_string(),
    };
    out.push(row("last upgrade", last, false, false));
    out
}

fn row(key: &'static str, text: String, attention: bool, urgent: bool) -> Row {
    Row {
        key,
        text,
        attention,
        urgent: urgent && attention,
    }
}

/// The one-line form for a prompt: `key:count` words for what needs attention,
/// a `!` after the number when it is urgent; empty when all is well.
pub fn short(f: &Facts) -> String {
    let mut words: Vec<String> = Vec::new();
    match f.behind {
        Some(n) if n > 0 => words.push(format!("up:{n}")),
        Some(_) if f.db_age_days.is_some_and(|d| d > STALE_DB_DAYS) => words.push("db:old".into()),
        None => words.push("up:?".into()),
        _ => {}
    }
    if f.news_unread > 0 {
        words.push(format!(
            "news:{}{}",
            f.news_unread,
            if f.news_critical > 0 { "!" } else { "" }
        ));
    }
    if f.holds > 0 {
        words.push(format!("held:{}", f.holds));
    }
    match &f.rebuilds {
        Ok(v) if !v.is_empty() => words.push(format!("rebuild:{}", v.len())),
        Err(_) => words.push("rebuild:?!".into()),
        _ => {}
    }
    if f.orphans > 0 {
        words.push(format!("orphans:{}", f.orphans));
    }
    if f.pacnew > 0 {
        words.push(format!("pacnew:{}", f.pacnew));
    }
    if !f.reboot.is_empty() {
        words.push("reboot".into());
    }
    if f.interrupted.is_some() {
        words.push("cut-off!".into());
    }
    words.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn human(b: u64) -> String {
        format!("{b} B")
    }
    fn date(t: u64) -> String {
        format!("t{t}")
    }
    fn quiet() -> Facts {
        Facts {
            now: 10 * 86_400,
            behind: Some(0),
            db_age_days: Some(1),
            news_cache_days: Some(0),
            rebuilds: Ok(Vec::new()),
            last_upgrade: Some(8 * 86_400),
            ..Facts::default()
        }
    }
    fn get<'a>(rs: &'a [Row], key: &str) -> &'a Row {
        rs.iter().find(|r| r.key == key).expect("row")
    }

    #[test]
    fn a_quiet_system_needs_no_attention_and_has_an_empty_short_line() {
        let f = quiet();
        let rs = rows(&f, &human, &date);
        assert!(rs.iter().all(|r| !r.attention), "{rs:?}");
        assert_eq!(short(&f), "");
        assert_eq!(get(&rs, "last upgrade").text, "t691200 (2 days ago)");
    }

    #[test]
    fn packages_behind_are_counted_with_the_age_of_the_databases() {
        let mut f = quiet();
        f.behind = Some(12);
        f.db_age_days = Some(2);
        let rs = rows(&f, &human, &date);
        assert_eq!(get(&rs, "packages").text, "12 behind (synced 2 days ago)");
        assert!(get(&rs, "packages").attention);
        assert_eq!(short(&f), "up:12");
    }

    #[test]
    fn old_databases_make_the_count_a_count_from_the_past() {
        let mut f = quiet();
        f.db_age_days = Some(9);
        let rs = rows(&f, &human, &date);
        assert!(get(&rs, "packages").attention);
        assert!(get(&rs, "packages").text.contains("from the past"));
        assert_eq!(short(&f), "db:old");
        f.behind = Some(3);
        assert_eq!(short(&f), "up:3");
    }

    #[test]
    fn databases_that_cannot_be_read_are_said_not_counted_as_none() {
        let mut f = quiet();
        f.behind = None;
        assert_eq!(short(&f), "up:?");
        assert!(get(&rows(&f, &human, &date), "packages").attention);
    }

    #[test]
    fn critical_news_is_urgent_and_marked_in_the_short_line() {
        let mut f = quiet();
        f.news_unread = 2;
        f.news_critical = 1;
        let rs = rows(&f, &human, &date);
        assert_eq!(get(&rs, "news").text, "2 unread, 1 critical");
        assert!(get(&rs, "news").urgent);
        assert_eq!(short(&f), "news:2!");
        f.news_critical = 0;
        assert_eq!(short(&f), "news:2");
        assert!(!get(&rows(&f, &human, &date), "news").urgent);
    }

    #[test]
    fn an_old_or_missing_news_cache_is_said() {
        let mut f = quiet();
        f.news_cache_days = Some(5);
        assert!(get(&rows(&f, &human, &date), "news")
            .text
            .contains("last fetched 5 days ago"));
        f.news_cache_days = None;
        assert!(get(&rows(&f, &human, &date), "news")
            .text
            .contains("no news has been fetched"));
        // not fetched is not "needs attention": nothing is known to be unread
        assert!(!get(&rows(&f, &human, &date), "news").attention);
    }

    #[test]
    fn holds_say_how_many_have_run_out() {
        let mut f = quiet();
        f.holds = 2;
        f.holds_expired = 1;
        let rs = rows(&f, &human, &date);
        assert_eq!(get(&rs, "held").text, "2 packages (1 run out)");
        assert_eq!(short(&f), "held:2");
        f.holds = 1;
        f.holds_expired = 0;
        assert_eq!(get(&rows(&f, &human, &date), "held").text, "1 package");
    }

    #[test]
    fn rebuilds_are_named_and_an_unreadable_record_is_urgent() {
        let mut f = quiet();
        f.rebuilds = Ok(vec!["sl".into(), "htop".into()]);
        let rs = rows(&f, &human, &date);
        assert_eq!(get(&rs, "source").text, "2 rebuilds waiting: sl, htop");
        assert_eq!(short(&f), "rebuild:2");
        f.rebuilds = Err("bad json".into());
        let rs = rows(&f, &human, &date);
        assert!(get(&rs, "source").urgent);
        assert_eq!(short(&f), "rebuild:?!");
    }

    #[test]
    fn orphans_and_pacnew_files_are_counted() {
        let mut f = quiet();
        f.orphans = 3;
        f.orphan_bytes = 100;
        f.pacnew = 1;
        let rs = rows(&f, &human, &date);
        assert_eq!(get(&rs, "orphans").text, "3 (100 B)");
        assert_eq!(get(&rs, ".pacnew").text, "1 file in /etc");
        assert_eq!(short(&f), "orphans:3 pacnew:1");
    }

    #[test]
    fn a_reboot_gives_its_reason_and_a_cut_off_transaction_is_urgent() {
        let mut f = quiet();
        f.reboot = vec!["linux 6.2 is installed, you are running 6.1".into()];
        f.interrupted = Some("upgrade of 4 packages".into());
        let rs = rows(&f, &human, &date);
        assert!(get(&rs, "reboot").text.starts_with("linux 6.2"));
        assert!(get(&rs, "interrupted").urgent);
        assert_eq!(short(&f), "reboot cut-off!");
    }

    #[test]
    fn the_short_line_keeps_a_fixed_order() {
        let f = Facts {
            behind: Some(1),
            news_unread: 1,
            holds: 1,
            rebuilds: Ok(vec!["a".into()]),
            orphans: 1,
            pacnew: 1,
            reboot: vec!["x".into()],
            interrupted: Some("y".into()),
            ..quiet()
        };
        assert_eq!(
            short(&f),
            "up:1 news:1 held:1 rebuild:1 orphans:1 pacnew:1 reboot cut-off!"
        );
    }

    #[test]
    fn ages_are_worded() {
        assert_eq!(days_ago(0), "today");
        assert_eq!(days_ago(1), "1 day ago");
        assert_eq!(days_ago(4), "4 days ago");
    }
}
