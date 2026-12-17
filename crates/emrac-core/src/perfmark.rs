//! `emrac perfmark` (u30): measuring emrac itself, cleanly. A command is run
//! several times as a separate process, each run reports its own time, CPU and
//! peak memory (the figures of the timing line, u28), and the runs are summarised:
//! the median first, because one slow run (a cold cache, another program) should
//! not say how fast emrac is. Only read-only commands are run, offline, so a
//! benchmark never changes the system and never waits for the network.
//!
//! This module holds what can be tested without running anything: which commands
//! may be measured, the statistics, the comparison with an earlier run, and the
//! wording. `commands/perfmark.rs` runs the processes.

use serde::{Deserialize, Serialize};

/// One run: from the child's own timing (`EMRAC_TIMING_FILE`), and the wall time
/// seen from outside (from the start of the process to its end, so the start-up
/// of the program is in it).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct Run {
    /// emrac's own time, in milliseconds: what the timing line calls `in`.
    pub own_ms: f64,
    pub cpu_ms: f64,
    pub peak_kib: u64,
    /// Seen from outside, in milliseconds.
    pub wall_ms: f64,
}

/// What the child writes to `EMRAC_TIMING_FILE`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct ChildTiming {
    pub own_ms: f64,
    pub wall_ms: f64,
    pub cpu_ms: f64,
    pub peak_kib: u64,
}

impl ChildTiming {
    pub fn from_sample(s: &crate::latency::Sample) -> Self {
        let ms = |d: std::time::Duration| d.as_secs_f64() * 1000.0;
        ChildTiming {
            own_ms: ms(s.own),
            wall_ms: ms(s.wall),
            cpu_ms: ms(s.cpu),
            peak_kib: s.peak_kib,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct Stats {
    pub min: f64,
    pub median: f64,
    pub mean: f64,
    pub p95: f64,
    pub max: f64,
    pub stddev: f64,
}

/// Summary of a set of numbers; `None` when there are none.
pub fn stats(values: &[f64]) -> Option<Stats> {
    if values.is_empty() {
        return None;
    }
    let mut v: Vec<f64> = values.to_vec();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = v.len();
    let mean = v.iter().sum::<f64>() / n as f64;
    let var = v.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n as f64;
    let median = if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    };
    // nearest rank: with 7 runs the p95 is the slowest, which is honest
    let rank = ((0.95 * n as f64).ceil() as usize).clamp(1, n);
    Some(Stats {
        min: v[0],
        median,
        mean,
        p95: v[rank - 1],
        max: v[n - 1],
        stddev: var.sqrt(),
    })
}

/// One measured command.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Measured {
    /// The command as typed after `emrac`, e.g. `deps pacman`.
    pub label: String,
    pub runs: Vec<Run>,
    /// Why it could not be measured (it failed); then `runs` is what was measured before.
    #[serde(default)]
    pub failure: Option<String>,
}

impl Measured {
    pub fn own(&self) -> Option<Stats> {
        stats(&self.runs.iter().map(|r| r.own_ms).collect::<Vec<_>>())
    }
    pub fn wall(&self) -> Option<Stats> {
        stats(&self.runs.iter().map(|r| r.wall_ms).collect::<Vec<_>>())
    }
    pub fn cpu(&self) -> Option<Stats> {
        stats(&self.runs.iter().map(|r| r.cpu_ms).collect::<Vec<_>>())
    }
    pub fn peak_kib(&self) -> u64 {
        self.runs.iter().map(|r| r.peak_kib).max().unwrap_or(0)
    }
}

/// A whole benchmark, as saved with `--save` and read with `--against`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Report {
    pub emrac: String,
    /// Unix seconds.
    pub at: u64,
    pub runs: usize,
    pub warmup: usize,
    pub cores: usize,
    pub commands: Vec<Measured>,
}

// ----------------------------------------------------- what may be measured

/// The commands that only read, and need neither root nor the network. A
/// benchmark runs each of them many times, so one that changes the system, asks
/// a question or waits for a download has no place here. Commands that read by
/// default but have a subcommand that writes (`config`, `pin`, `policy`,
/// `from-source`, `cache`, `snapshot`) are left out whole.
pub const READ_ONLY: &[&str] = &[
    "status",
    "emracfetch",
    "deps",
    "rdeps",
    "why",
    "orphans",
    "tree",
    "graph",
    "impact",
    "cycles",
    "doctor",
    "history",
    "timeline",
    "strays",
    "linkcheck",
    "verify",
    "news",
    "stats",
    "report",
    "eta",
    "ui",
    "recommend",
    "explain",
    "score",
    "vulns",
    "info",
    "search",
];

/// Commands that read but would use the network without `--offline`: they are run
/// with it, so what is measured is emrac and not the connection.
pub const NEEDS_OFFLINE: &[&str] = &[
    "news",
    "eta",
    "recommend",
    "explain",
    "score",
    "vulns",
    "info",
    "search",
    "doctor",
    "linkcheck",
    "install",
    "upgrade",
];

/// The subcommand in a list of arguments (the first that is not a flag).
pub fn subcommand(args: &[String]) -> Option<&str> {
    args.iter()
        .map(String::as_str)
        .find(|a| !a.starts_with('-'))
}

/// Commands that change the system, but only when run for real: with `--dry-run` they make the plan
/// and stop, which is a read, and the cost people notice most (the plan is what precedes every
/// install and upgrade).
pub const PLAN_ONLY: &[&str] = &["install", "upgrade"];

/// `Ok` when the command may be benchmarked; else why not.
pub fn allowed(args: &[String]) -> Result<(), String> {
    let dry = args.iter().any(|a| a == "--dry-run" || a == "-n");
    let plan = subcommand(args).is_some_and(|s| PLAN_ONLY.contains(&s)) && dry;
    let flags_that_change = ["--yes", "-y", "--dry-run", "-n"];
    if let Some(f) = args.iter().find(|a| {
        flags_that_change.contains(&a.as_str())
            && !(plan && matches!(a.as_str(), "--dry-run" | "-n"))
    }) {
        return Err(format!(
            "{f} has no place in a benchmark: only commands that read are measured"
        ));
    }
    if plan {
        return Ok(());
    }
    let Some(sub) = subcommand(args) else {
        // `--version` and `--help` are measured too: they are the start-up cost
        return if args
            .iter()
            .any(|a| a == "--version" || a == "-V" || a == "--help" || a == "-h")
        {
            Ok(())
        } else {
            Err("no command to measure".into())
        };
    };
    if READ_ONLY.contains(&sub) {
        Ok(())
    } else {
        Err(format!(
            "`{sub}` is not measured: perfmark runs only commands that read ({})",
            READ_ONLY.join(", ")
        ))
    }
}

/// The arguments the child is run with: the command, and `--offline` where the
/// command would go to the network.
pub fn child_args(args: &[String]) -> Vec<String> {
    let mut out: Vec<String> = args.to_vec();
    if subcommand(args).is_some_and(|s| NEEDS_OFFLINE.contains(&s))
        && !args.iter().any(|a| a == "--offline")
    {
        out.insert(0, "--offline".into());
    }
    out
}

/// What is measured when no command is named: the start-up, then the commands a
/// person runs all the time. `full` adds the slower ones.
pub fn default_suite(full: bool) -> Vec<Vec<String>> {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let mut suite = vec![
        s(&["--version"]),
        s(&["--help"]),
        s(&["status", "--short"]),
        s(&["status"]),
        s(&["orphans"]),
        s(&["history"]),
        s(&["deps", "pacman"]),
        s(&["rdeps", "pacman"]),
        s(&["tree", "pacman"]),
        s(&["cycles"]),
        s(&["install", "--dry-run", "ripgrep"]),
    ];
    if full {
        suite.extend([
            s(&["doctor"]),
            s(&["timeline"]),
            s(&["strays"]),
            s(&["linkcheck"]),
            s(&["verify", "pacman"]),
            s(&["upgrade", "--dry-run"]),
        ]);
    }
    suite
}

// ------------------------------------------------------ where runs are kept

/// The directory saved runs go to: `perf.dir` (`~/` is the home directory), or
/// `emrac-perf/` in emrac's own directory on this machine.
pub fn perf_dir(configured: &str, home: &str) -> std::path::PathBuf {
    let dir = configured.trim();
    if let Some(rest) = dir.strip_prefix("~/") {
        std::path::Path::new(home).join(rest)
    } else if dir.starts_with('/') {
        std::path::PathBuf::from(dir)
    } else {
        std::path::Path::new(home).join(".local/share/emrac/emrac-perf")
    }
}

/// The file a name stands for. A bare name (`before`, `v0.3.1`) is in the
/// directory, with `.json` added; a name with a `/` in it is a path and is used
/// as it is, so a file kept somewhere else can still be compared with.
pub fn saved_path(name: &str, dir: &std::path::Path) -> std::path::PathBuf {
    if name.contains('/') {
        return std::path::PathBuf::from(name);
    }
    if name.ends_with(".json") {
        dir.join(name)
    } else {
        dir.join(format!("{name}.json"))
    }
}

/// A name that can be a file's name: not empty, no `/`, not a dot name.
pub fn valid_name(name: &str) -> Result<(), String> {
    if name.is_empty() || name == "." || name == ".." || name.starts_with('.') {
        return Err("a name for the saved run is needed (for example `--save before`)".into());
    }
    if name.contains('\0') {
        return Err("a name cannot contain a NUL".into());
    }
    Ok(())
}

// ------------------------------------------------------------ the comparison

/// How a median compares with the earlier one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Change {
    Same,
    /// Faster, by this many percent.
    Faster(f64),
    /// Slower, by this many percent.
    Slower(f64),
}

/// `now` against `before`, both medians in milliseconds. A difference smaller
/// than 5 % or than a millisecond is noise, not a change; so is one inside the
/// spread of the runs (`spread`: the larger standard deviation, in milliseconds).
pub fn compare(before: f64, now: f64, spread: f64) -> Change {
    let diff = now - before;
    if before <= 0.0 || diff.abs() < 1.0 || diff.abs() < spread || (diff / before).abs() < 0.05 {
        return Change::Same;
    }
    let pct = diff / before * 100.0;
    if diff < 0.0 {
        Change::Faster(-pct)
    } else {
        Change::Slower(pct)
    }
}

// ------------------------------------------------------------------ wording

/// `640 µs`, `7.4 ms`, `38 ms`, `0.31 s`, `4.2 s`, `12 s`.
pub fn ms_text(ms: f64) -> String {
    if ms < 1.0 {
        format!("{:.0} \u{b5}s", ms * 1000.0)
    } else if ms < 10.0 {
        format!("{ms:.1} ms")
    } else if ms < 1000.0 {
        format!("{ms:.0} ms")
    } else if ms < 10_000.0 {
        format!("{:.2} s", ms / 1000.0)
    } else {
        format!("{:.0} s", ms / 1000.0)
    }
}

/// One glyph per run, from the fastest to the slowest of them, so a stable
/// command is a flat line and a jumpy one is not. `glyphs` is the style's ramp.
pub fn spark(values: &[f64], glyphs: &[&str]) -> String {
    if values.is_empty() || glyphs.is_empty() {
        return String::new();
    }
    let lo = values.iter().cloned().fold(f64::INFINITY, f64::min);
    // the scale is at least 30 % of the fastest run: a few percent of difference stays
    // near the bottom, a flat line and not a staircase; a run that is really slower is a full bar
    let hi = values
        .iter()
        .cloned()
        .fold(f64::NEG_INFINITY, f64::max)
        .max(lo * 1.30);
    values
        .iter()
        .map(|v| {
            let i = if hi - lo < 1e-9 {
                0
            } else {
                (((v - lo) / (hi - lo)) * (glyphs.len() - 1) as f64).round() as usize
            };
            glyphs[i.min(glyphs.len() - 1)]
        })
        .collect()
}

/// The spread of the runs that one odd run cannot move: the median absolute
/// deviation (scaled to read like a standard deviation) over the median, so six
/// runs at 5.1 ms and one at 9.6 ms are steady, with an outlier, not noisy.
pub fn robust_spread(values: &[f64]) -> f64 {
    let Some(s) = stats(values) else {
        return 0.0;
    };
    if s.median <= 0.0 {
        return 0.0;
    }
    let deviations: Vec<f64> = values.iter().map(|v| (v - s.median).abs()).collect();
    let mad = stats(&deviations).map_or(0.0, |d| d.median);
    mad * 1.4826 / s.median
}

/// `steady` when the runs agree to within 5 %, `some spread` to 15 %, else `noisy`.
pub fn steadiness(values: &[f64]) -> &'static str {
    let spread = robust_spread(values);
    if spread < 0.05 {
        "steady"
    } else if spread < 0.15 {
        "some spread"
    } else {
        "noisy"
    }
}

/// The runs that were far slower than the rest (over one and a half times the
/// median): said as outliers, since the median is not moved by them.
pub fn slow_runs(values: &[f64]) -> Vec<f64> {
    let Some(s) = stats(values) else {
        return Vec::new();
    };
    values
        .iter()
        .copied()
        .filter(|v| s.median > 0.0 && *v > s.median * 1.5 && *v - s.median >= 1.0)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn the_statistics_of_a_few_runs() {
        let s = stats(&[10.0, 30.0, 20.0, 50.0, 40.0]).unwrap();
        assert_eq!((s.min, s.median, s.max), (10.0, 30.0, 50.0));
        assert_eq!(s.mean, 30.0);
        assert_eq!(s.p95, 50.0);
        assert!((s.stddev - 14.142).abs() < 0.01);
        assert!(stats(&[]).is_none());
        // an even count: the middle two
        assert_eq!(stats(&[1.0, 2.0, 3.0, 4.0]).unwrap().median, 2.5);
        // one run is its own median and spread-free
        let one = stats(&[7.0]).unwrap();
        assert_eq!((one.median, one.p95, one.stddev), (7.0, 7.0, 0.0));
    }

    #[test]
    fn one_slow_run_does_not_move_the_median() {
        let s = stats(&[10.0, 10.0, 11.0, 10.0, 90.0]).unwrap();
        assert_eq!(s.median, 10.0);
        assert!(s.mean > 20.0);
    }

    #[test]
    fn only_commands_that_read_are_measured() {
        assert!(allowed(&a(&["status"])).is_ok());
        assert!(allowed(&a(&["deps", "pacman"])).is_ok());
        assert!(allowed(&a(&["--version"])).is_ok());
        assert!(allowed(&a(&["--help"])).is_ok());
        for bad in [
            &["install", "foo"][..],
            &["upgrade"],
            &["remove", "x"],
            &["rollback"],
            &["pin"],
            &["config", "set"],
            &["cache", "clean"],
        ] {
            assert!(allowed(&a(bad)).is_err(), "{bad:?}");
        }
        assert!(allowed(&a(&["status", "--dry-run"])).is_err());
        // the plan of an install or an upgrade is a read; doing it is not, and neither is saying yes
        assert!(allowed(&a(&["install", "--dry-run", "ripgrep"])).is_ok());
        assert!(allowed(&a(&["upgrade", "-n"])).is_ok());
        assert!(allowed(&a(&["install", "--dry-run", "--yes", "ripgrep"])).is_err());
        assert!(allowed(&a(&["remove", "--dry-run", "x"])).is_err());
        assert!(allowed(&[]).is_err());
        let why = allowed(&a(&["upgrade"])).unwrap_err();
        assert!(why.contains("`upgrade` is not measured"), "{why}");
    }

    #[test]
    fn what_would_use_the_network_is_run_offline() {
        assert_eq!(child_args(&a(&["news"])), a(&["--offline", "news"]));
        assert_eq!(child_args(&a(&["doctor"])), a(&["--offline", "doctor"]));
        assert_eq!(child_args(&a(&["status"])), a(&["status"]));
        assert_eq!(
            child_args(&a(&["--offline", "news"])),
            a(&["--offline", "news"])
        );
    }

    #[test]
    fn every_command_in_the_default_suite_may_be_measured() {
        for full in [false, true] {
            for cmd in default_suite(full) {
                assert!(allowed(&cmd).is_ok(), "{cmd:?}");
            }
        }
        assert!(default_suite(true).len() > default_suite(false).len());
    }

    #[test]
    fn a_change_is_a_change_only_beyond_the_noise() {
        assert_eq!(compare(100.0, 102.0, 0.0), Change::Same);
        assert_eq!(compare(100.0, 140.0, 0.0), Change::Slower(40.0));
        assert_eq!(compare(100.0, 60.0, 0.0), Change::Faster(40.0));
        // inside the spread of the runs
        assert_eq!(compare(100.0, 130.0, 40.0), Change::Same);
        // under a millisecond
        assert_eq!(compare(1.0, 1.9, 0.0), Change::Same);
        assert_eq!(compare(0.0, 5.0, 0.0), Change::Same);
    }

    #[test]
    fn times_are_worded_for_a_glance() {
        assert_eq!(ms_text(0.64), "640 \u{b5}s");
        assert_eq!(ms_text(7.43), "7.4 ms");
        assert_eq!(ms_text(38.4), "38 ms");
        assert_eq!(ms_text(310.0), "310 ms");
        assert_eq!(ms_text(4200.0), "4.20 s");
        assert_eq!(ms_text(12_400.0), "12 s");
    }

    #[test]
    fn the_runs_are_drawn_from_fastest_to_slowest() {
        let g = ["a", "b", "c", "d"];
        assert_eq!(spark(&[1.0, 2.0, 3.0, 4.0], &g), "abcd");
        assert_eq!(spark(&[5.0, 5.0, 5.0], &g), "aaa");
        // a few percent of difference stays at the bottom; a run that is really slower is the top
        assert!(spark(&[5.0, 5.2, 5.1, 5.3], &g)
            .chars()
            .all(|c| c == 'a' || c == 'b'));
        assert_eq!(spark(&[5.0, 5.0, 9.4, 5.1], &g), "aada");
        assert_eq!(spark(&[], &g), "");
    }

    #[test]
    fn steadiness_is_said_in_words() {
        assert_eq!(steadiness(&[100.0, 101.0, 99.0, 100.0]), "steady");
        assert_eq!(steadiness(&[10.0, 100.0, 20.0, 200.0]), "noisy");
        assert_eq!(
            steadiness(&[100.0, 108.0, 92.0, 104.0, 97.0]),
            "some spread"
        );
    }

    #[test]
    fn one_odd_run_is_an_outlier_not_noise() {
        // six at 5.1 ms and one at 9.6 ms: what a benchmark on a real machine looks like
        let runs = [5.1, 9.6, 5.1, 5.1, 5.1, 5.1, 5.1];
        assert_eq!(steadiness(&runs), "steady");
        assert_eq!(slow_runs(&runs), vec![9.6]);
        // a slower run that is within the usual spread, or only microseconds slower, is not called out
        assert!(slow_runs(&[5.0, 5.2, 5.1, 5.3]).is_empty());
        assert!(slow_runs(&[0.7, 1.1, 0.7, 0.7]).is_empty());
        assert!(slow_runs(&[]).is_empty());
        assert_eq!(robust_spread(&[]), 0.0);
    }

    #[test]
    fn a_saved_run_is_found_in_the_directory_by_its_name() {
        let dir = std::path::Path::new("/h/.local/share/emrac/emrac-perf");
        assert_eq!(saved_path("before", dir), dir.join("before.json"));
        assert_eq!(saved_path("before.json", dir), dir.join("before.json"));
        assert_eq!(saved_path("v0.3.1", dir), dir.join("v0.3.1.json"));
        // a path is a path
        assert_eq!(
            saved_path("/tmp/x/before.json", dir),
            std::path::PathBuf::from("/tmp/x/before.json")
        );
        assert_eq!(saved_path("./b", dir), std::path::PathBuf::from("./b"));
    }

    #[test]
    fn the_directory_is_emracs_own_unless_configured() {
        use std::path::PathBuf;
        assert_eq!(
            perf_dir("", "/home/a"),
            PathBuf::from("/home/a/.local/share/emrac/emrac-perf")
        );
        assert_eq!(
            perf_dir("/data/perf", "/home/a"),
            PathBuf::from("/data/perf")
        );
        assert_eq!(
            perf_dir("~/bench", "/home/a"),
            PathBuf::from("/home/a/bench")
        );
        // a relative path is not taken to mean anywhere in particular
        assert_eq!(
            perf_dir("rel/dir", "/home/a"),
            PathBuf::from("/home/a/.local/share/emrac/emrac-perf")
        );
    }

    #[test]
    fn a_name_for_a_saved_run_must_be_a_name() {
        assert!(valid_name("before").is_ok());
        assert!(valid_name("v0.3.1-nightly").is_ok());
        for bad in ["", ".", "..", ".hidden"] {
            assert!(valid_name(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn a_report_survives_being_saved_and_read() {
        let r = Report {
            emrac: "0.3.0".into(),
            at: 5,
            runs: 2,
            warmup: 1,
            cores: 8,
            commands: vec![Measured {
                label: "status".into(),
                runs: vec![Run {
                    own_ms: 1.0,
                    cpu_ms: 1.0,
                    peak_kib: 10,
                    wall_ms: 2.0,
                }],
                failure: None,
            }],
        };
        let text = serde_json::to_string(&r).unwrap();
        assert_eq!(serde_json::from_str::<Report>(&text).unwrap(), r);
        // a report from before `failure` existed still reads
        let old = text.replace(",\"failure\":null", "");
        assert!(serde_json::from_str::<Report>(&old).is_ok());
    }
}
