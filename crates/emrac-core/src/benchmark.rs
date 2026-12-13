//! `emrac benchmark` (u9): what an installed package costs to start.
//!
//! One executable at a time is run as `<exe> --version` with stdin closed,
//! output discarded and an empty directory as its working directory: the first
//! run, then the median of the further runs, and the largest resident set seen.
//! This is the cost of starting the program, not of a workload, and the report
//! says so. See `docs/plan/r3/u9-stats-benchmark.md`.

use std::fs;
use std::io::Write;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::{Error, Result};

/// Newest records kept in the benchmarks file.
pub const KEEP_RECORDS: usize = 200;
/// A run longer than this is killed and reported as not finished.
pub const RUN_LIMIT: Duration = Duration::from_secs(10);
pub const DEFAULT_RUNS: u32 = 5;
pub const MAX_RUNS: u32 = 50;

/// One run of a program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Run {
    pub micros: u64,
    /// Largest resident set, in KiB (`ru_maxrss`).
    pub max_rss_kib: u64,
    pub exit_ok: bool,
}

/// What `measure` found for one executable.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Measurement {
    pub exe: String,
    pub size_bytes: u64,
    /// The first run, in microseconds; `None` when it did not finish.
    pub first_micros: Option<u64>,
    /// Median of the later runs; `None` when none finished.
    pub warm_micros: Option<u64>,
    pub runs: u32,
    pub max_rss_kib: u64,
    /// What a program that does nothing reports when started the same way. On
    /// Linux a child's peak starts at the launcher's own size, so a figure
    /// that is not above this says nothing about the program.
    #[serde(default)]
    pub floor_rss_kib: u64,
    /// At least one run exited non-zero (many tools reject `--version`).
    pub nonzero_exit: bool,
    /// How many runs did not finish within the limit.
    pub timeouts: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BenchRecord {
    /// Unix seconds.
    pub time: u64,
    pub package: String,
    pub version: String,
    pub installed_size: u64,
    pub cores: u32,
    pub measurement: Measurement,
}

pub fn median(values: &mut [u64]) -> Option<u64> {
    if values.is_empty() {
        return None;
    }
    values.sort_unstable();
    let mid = values.len() / 2;
    Some(if values.len() % 2 == 1 {
        values[mid]
    } else {
        (values[mid - 1] + values[mid]) / 2
    })
}

/// Runs `exe --version` once in `cwd`; `None` when it did not finish in `limit`.
pub fn run_once(exe: &Path, cwd: &Path, limit: Duration) -> Result<Option<Run>> {
    let mut command = Command::new(exe);
    command.arg("--version").current_dir(cwd);
    run_command(&mut command, &exe.display().to_string(), limit)
}

/// Runs a prepared command once with no input and its output discarded, in its own
/// process group; `None` when it did not finish in `limit` (it is killed).
pub fn run_command(command: &mut Command, label: &str, limit: Duration) -> Result<Option<Run>> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // Its own process group, so a timeout kills what it started too.
    command.process_group(0);
    let start = Instant::now();
    let mut attempts = 0;
    let child = loop {
        match command.spawn() {
            Ok(child) => break child,
            // Another thread forked while this file was still open for writing.
            Err(e) if e.raw_os_error() == Some(libc::ETXTBSY) && attempts < 20 => {
                attempts += 1;
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(e) => return Err(Error::Benchmark(format!("{label}: {e}"))),
        }
    };
    let pid = child.id() as libc::pid_t;
    // The child is reaped by wait4 below, not by `Child`.
    std::mem::forget(child);
    loop {
        let mut status: libc::c_int = 0;
        let mut usage: libc::rusage = unsafe { std::mem::zeroed() };
        let r = unsafe { libc::wait4(pid, &mut status, libc::WNOHANG, &mut usage) };
        if r == pid {
            return Ok(Some(Run {
                micros: start.elapsed().as_micros() as u64,
                max_rss_kib: usage.ru_maxrss.max(0) as u64,
                exit_ok: libc::WIFEXITED(status) && libc::WEXITSTATUS(status) == 0,
            }));
        }
        if r < 0 {
            return Err(Error::Benchmark(format!("{label}: lost the process")));
        }
        if start.elapsed() >= limit {
            unsafe {
                libc::kill(-pid, libc::SIGKILL);
                let mut status: libc::c_int = 0;
                libc::waitpid(pid, &mut status, 0);
            }
            return Ok(None);
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Peak size reported for a program that does nothing, started as the others are.
fn launcher_floor(cwd: &Path, limit: Duration) -> u64 {
    ["/usr/bin/true", "/bin/true"]
        .iter()
        .find_map(|p| run_once(Path::new(p), cwd, limit).ok().flatten())
        .map_or(0, |r| r.max_rss_kib)
}

impl Measurement {
    /// The memory figure that means something: `Some` only when the peak is
    /// clearly above the launcher's floor.
    pub fn real_rss_kib(&self) -> Option<u64> {
        (self.max_rss_kib > self.floor_rss_kib + 512).then_some(self.max_rss_kib)
    }
}

/// `runs` further runs after the first.
pub fn measure(exe: &Path, runs: u32, limit: Duration) -> Result<Measurement> {
    let runs = runs.clamp(1, MAX_RUNS);
    let size_bytes = fs::metadata(exe).map(|m| m.len()).unwrap_or(0);
    static COUNTER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let cwd = std::env::temp_dir().join(format!(
        "emrac-bench-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    fs::create_dir_all(&cwd).map_err(|e| Error::Benchmark(format!("{}: {e}", cwd.display())))?;
    let mut m = Measurement {
        exe: exe.display().to_string(),
        size_bytes,
        first_micros: None,
        warm_micros: None,
        runs,
        max_rss_kib: 0,
        floor_rss_kib: launcher_floor(&cwd, limit),
        nonzero_exit: false,
        timeouts: 0,
    };
    let mut warm: Vec<u64> = Vec::new();
    let mut outcome = Ok(());
    for i in 0..=runs {
        match run_once(exe, &cwd, limit) {
            Ok(Some(run)) => {
                m.max_rss_kib = m.max_rss_kib.max(run.max_rss_kib);
                m.nonzero_exit |= !run.exit_ok;
                if i == 0 {
                    m.first_micros = Some(run.micros);
                } else {
                    warm.push(run.micros);
                }
            }
            Ok(None) => {
                m.timeouts += 1;
                // A program that waits for input will do so every time.
                if i == 0 {
                    break;
                }
            }
            Err(e) => {
                outcome = Err(e);
                break;
            }
        }
    }
    let _ = fs::remove_dir_all(&cwd);
    outcome?;
    m.warm_micros = median(&mut warm);
    Ok(m)
}

fn store_path() -> Result<PathBuf> {
    let home = std::env::var("HOME").map_err(|_| Error::NoDataDir)?;
    Ok(PathBuf::from(home).join(".local/share/emrac/benchmarks.jsonl"))
}

fn append_to<T: Serialize>(path: &Path, record: &T) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut lines: Vec<String> = fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect();
    lines.push(serde_json::to_string(record).unwrap_or_default());
    if lines.len() > KEEP_RECORDS {
        lines.drain(..lines.len() - KEEP_RECORDS);
    }
    let tmp = path.with_extension("jsonl.tmp");
    let mut f = fs::File::create(&tmp)?;
    f.write_all((lines.join("\n") + "\n").as_bytes())?;
    f.sync_all()?;
    fs::rename(tmp, path)
}

fn read_from<T: serde::de::DeserializeOwned>(path: &Path) -> Vec<T> {
    fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect()
}

pub fn record(record: &BenchRecord) -> Result<()> {
    let path = store_path()?;
    append_to(&path, record).map_err(|e| Error::Benchmark(format!("{}: {e}", path.display())))
}

/// Earlier results for `package`, oldest first.
pub fn history(package: &str) -> Vec<BenchRecord> {
    store_path()
        .map(|p| read_from::<BenchRecord>(&p))
        .unwrap_or_default()
        .into_iter()
        .filter(|r| r.package == package)
        .collect()
}

// ---- u36: the installed build against the repository's, on a command the user chooses

/// Timed runs per side of a comparison, by default and at most / at least.
pub const COMPARE_RUNS: u32 = 9;
pub const COMPARE_MIN_RUNS: u32 = 3;
/// One run of a compared command may take this long.
pub const COMPARE_LIMIT: Duration = Duration::from_secs(60);
/// A difference smaller than this (in percent) is never called a difference.
pub const MIN_EFFECT_PCT: f64 = 3.0;
/// Comparisons kept.
pub const KEEP_COMPARISONS: usize = 200;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    /// The installed build is faster beyond the noise.
    Faster,
    /// No difference larger than the noise.
    Same,
    /// The installed build is slower beyond the noise.
    Slower,
}

/// The installed build of a package timed against the repository's build of the same
/// version, on one command line.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Comparison {
    /// Unix seconds.
    pub time: u64,
    pub package: String,
    pub version: String,
    pub command: String,
    /// Timed runs on each side.
    pub runs: u32,
    pub installed_micros: u64,
    pub official_micros: u64,
    /// Positive: the installed build is faster than the official one.
    pub faster_pct: f64,
    /// Differences inside this (percent) are noise.
    pub margin_pct: f64,
    pub outcome: Outcome,
}

/// The middle value's distance from it, as the median of the distances, in percent of the median:
/// a spread that one odd run does not move.
pub fn spread_pct(values: &[u64]) -> f64 {
    let mut v = values.to_vec();
    let Some(mid) = median(&mut v) else {
        return 0.0;
    };
    if mid == 0 {
        return 0.0;
    }
    let mut dev: Vec<u64> = values.iter().map(|x| x.abs_diff(mid)).collect();
    median(&mut dev).unwrap_or(0) as f64 / mid as f64 * 100.0
}

/// The verdict on two sets of run times (microseconds), `None` with fewer than
/// `COMPARE_MIN_RUNS` on either side. Returns (installed median, official median, faster %, margin %).
pub fn judge(installed: &[u64], official: &[u64]) -> Option<(u64, u64, f64, f64, Outcome)> {
    if installed.len() < COMPARE_MIN_RUNS as usize || official.len() < COMPARE_MIN_RUNS as usize {
        return None;
    }
    let a = median(&mut installed.to_vec())?;
    let b = median(&mut official.to_vec())?;
    if b == 0 {
        return None;
    }
    let faster = (b as f64 - a as f64) / b as f64 * 100.0;
    let noise = spread_pct(installed).max(spread_pct(official));
    let margin = MIN_EFFECT_PCT.max(2.0 * noise);
    let outcome = if faster > margin {
        Outcome::Faster
    } else if faster < -margin {
        Outcome::Slower
    } else {
        Outcome::Same
    };
    Some((a, b, faster, margin, outcome))
}

/// The first word of a command line when it is the bare name of a program (no path, no
/// assignment), which is what has to be swapped for the repository's build.
pub fn first_program(command: &str) -> Option<&str> {
    let word = command.split_whitespace().next()?;
    let plain = word
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '+' | '-'));
    plain.then_some(word)
}

/// `PATH` with the directories in `front` (`a:b`) ahead of it.
pub fn path_with_front(front: &str, path: Option<&str>) -> String {
    match path {
        Some(p) if !p.is_empty() => format!("{front}:{p}"),
        _ => front.to_string(),
    }
}

/// Runs `command` through `sh -c` in `cwd`; `front` puts a directory ahead on `PATH`.
fn shell_run(
    command: &str,
    cwd: &Path,
    front: Option<&str>,
    limit: Duration,
) -> Result<Option<Run>> {
    let mut c = Command::new("sh");
    c.arg("-c").arg(command).current_dir(cwd);
    if let Some(dir) = front {
        c.env(
            "PATH",
            path_with_front(dir, std::env::var("PATH").ok().as_deref()),
        );
    }
    run_command(&mut c, command, limit)
}

/// The directories the installed package's programs live in. The installed side gets them in
/// front of `PATH` just as the official side gets its own, so neither pays for a longer search.
pub const INSTALLED_FRONT: &str = "/usr/bin:/usr/sbin";

/// Whether the official side goes first in timed run `i`. The order alternates, installed
/// first then official first (A B, B A, A B, ...), so that whatever favours the side that runs
/// second (a warmer CPU, the cache, work the kernel finishes after a process ends) falls on both.
pub fn official_first(i: u32) -> bool {
    i % 2 == 1
}

/// Times `command` `runs` times on each side: the installed build (`INSTALLED_FRONT` ahead of
/// `PATH`) and the official one (the directories of `official_front`, `a:b`, ahead of `PATH`),
/// in an alternating order (see `official_first`), after one untimed run of each. `Err` when a
/// run does not finish in `limit`. Returns the times, installed first.
pub fn compare_runs(
    command: &str,
    official_front: &str,
    cwd: &Path,
    runs: u32,
    limit: Duration,
    mut progress: impl FnMut(u32, u32),
) -> Result<(Vec<u64>, Vec<u64>)> {
    let runs = runs.clamp(COMPARE_MIN_RUNS, MAX_RUNS);
    let unfinished = || {
        Error::Benchmark(format!(
            "`{command}` did not finish within {} s; choose a shorter command",
            limit.as_secs()
        ))
    };
    let time = |front: &str| -> Result<u64> {
        Ok(shell_run(command, cwd, Some(front), limit)?
            .ok_or_else(unfinished)?
            .micros)
    };
    // one untimed run of each: caches, dynamic linking
    time(INSTALLED_FRONT)?;
    time(official_front)?;
    let mut installed = Vec::new();
    let mut official = Vec::new();
    for i in 0..runs {
        progress(i, runs);
        if official_first(i) {
            official.push(time(official_front)?);
            installed.push(time(INSTALLED_FRONT)?);
        } else {
            installed.push(time(INSTALLED_FRONT)?);
            official.push(time(official_front)?);
        }
    }
    Ok((installed, official))
}

/// The repository's own programs of the installed version, unpacked into a scratch directory
/// that is removed when this is dropped. Nothing is installed.
pub struct OfficialBuild {
    pub version: String,
    /// `usr/bin:usr/sbin` of the unpacked package, for the front of `PATH`.
    pub path_front: String,
    scratch: PathBuf,
}

impl Drop for OfficialBuild {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.scratch);
    }
}

/// `builddate` of a package file (`.PKGINFO`), to tell the repository's build from one made here.
pub fn package_build_date(file: &Path) -> Option<u64> {
    let out = Command::new("bsdtar")
        .arg("-xOf")
        .arg(file)
        .arg(".PKGINFO")
        .stdin(Stdio::null())
        .output()
        .ok()?;
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .find_map(|l| l.strip_prefix("builddate = ")?.trim().parse().ok())
}

/// Unpacks `usr/bin` and `usr/sbin` of `package` into a fresh scratch directory.
pub fn unpack_programs(package: &Path, version: &str) -> Result<OfficialBuild> {
    static COUNTER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let scratch = std::env::temp_dir().join(format!(
        "emrac-official-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    fs::create_dir_all(&scratch)
        .map_err(|e| Error::Benchmark(format!("{}: {e}", scratch.display())))?;
    let build = OfficialBuild {
        version: version.to_string(),
        path_front: format!(
            "{}:{}",
            scratch.join("usr/bin").display(),
            scratch.join("usr/sbin").display()
        ),
        scratch: scratch.clone(),
    };
    // a package without one of the two directories makes bsdtar complain; what is there is unpacked
    for dir in ["usr/bin", "usr/sbin"] {
        let _ = Command::new("bsdtar")
            .arg("-xf")
            .arg(package)
            .arg("-C")
            .arg(&scratch)
            .arg(dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    let any = ["usr/bin", "usr/sbin"]
        .iter()
        .any(|d| fs::read_dir(scratch.join(d)).is_ok_and(|mut it| it.next().is_some()));
    if !any {
        return Err(Error::Benchmark(format!(
            "{} has no programs in usr/bin or usr/sbin",
            package.display()
        )));
    }
    Ok(build)
}

fn comparisons_path() -> Result<PathBuf> {
    let home = std::env::var("HOME").map_err(|_| Error::NoDataDir)?;
    Ok(PathBuf::from(home).join(".local/share/emrac/comparisons.jsonl"))
}

fn append_comparison_to(path: &Path, c: &Comparison) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut lines: Vec<String> = fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect();
    lines.push(serde_json::to_string(c).unwrap_or_default());
    if lines.len() > KEEP_COMPARISONS {
        lines.drain(..lines.len() - KEEP_COMPARISONS);
    }
    let tmp = path.with_extension("jsonl.tmp");
    let mut f = fs::File::create(&tmp)?;
    f.write_all((lines.join("\n") + "\n").as_bytes())?;
    f.sync_all()?;
    fs::rename(tmp, path)
}

pub fn record_comparison(c: &Comparison) -> Result<()> {
    let path = comparisons_path()?;
    append_comparison_to(&path, c).map_err(|e| Error::Benchmark(format!("{}: {e}", path.display())))
}

/// Earlier comparisons for `package`, oldest first.
pub fn comparisons(package: &str) -> Vec<Comparison> {
    comparisons_path()
        .map(|p| read_from::<Comparison>(&p))
        .unwrap_or_default()
        .into_iter()
        .filter(|c| c.package == package)
        .collect()
}

/// The newest comparison for `package`.
pub fn latest_comparison(package: &str) -> Option<Comparison> {
    comparisons(package).into_iter().next_back()
}

/// The files of a package that `benchmark` may run: regular executables
/// directly in `/usr/bin` or `/usr/sbin`, from the list pacman recorded.
pub fn runnable(files: &[String], root: &Path) -> Vec<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    files
        .iter()
        .filter(|f| {
            ["usr/bin/", "usr/sbin/"].iter().any(|dir| {
                f.strip_prefix(dir)
                    .is_some_and(|rest| !rest.is_empty() && !rest.contains('/'))
            })
        })
        .map(|f| root.join(f))
        .filter(|p| {
            fs::symlink_metadata(p)
                .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
                .unwrap_or(false)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("emrac-bench-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn script(dir: &Path, name: &str, body: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let p = dir.join(name);
        fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
        p
    }

    #[test]
    fn the_median_of_odd_even_and_no_values() {
        assert_eq!(median(&mut []), None);
        assert_eq!(median(&mut [5]), Some(5));
        assert_eq!(median(&mut [9, 1, 5]), Some(5));
        assert_eq!(median(&mut [4, 1, 3, 2]), Some(2));
    }

    #[test]
    fn a_quick_program_gets_a_first_and_a_warm_time() {
        let d = scratch("quick");
        let exe = script(&d, "quick", "exit 0");
        let m = measure(&exe, 3, Duration::from_secs(5)).unwrap();
        assert!(m.first_micros.is_some() && m.warm_micros.is_some());
        assert_eq!((m.runs, m.timeouts), (3, 0));
        assert!(!m.nonzero_exit);
        assert!(m.max_rss_kib > 0);
        assert!(m.size_bytes > 0);
        // a script that does nothing is not above the floor of one that does nothing
        assert_eq!(
            m.real_rss_kib().is_some(),
            m.max_rss_kib > m.floor_rss_kib + 512
        );
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_program_that_rejects_the_flag_is_flagged_but_still_timed() {
        let d = scratch("reject");
        let exe = script(&d, "reject", "exit 3");
        let m = measure(&exe, 2, Duration::from_secs(5)).unwrap();
        assert!(m.nonzero_exit && m.first_micros.is_some());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_program_that_never_finishes_is_killed_and_no_time_is_invented() {
        let d = scratch("hang");
        let exe = script(&d, "hang", "sleep 30");
        let start = Instant::now();
        let m = measure(&exe, 3, Duration::from_millis(200)).unwrap();
        assert!(start.elapsed() < Duration::from_secs(5), "it was killed");
        assert_eq!((m.first_micros, m.warm_micros), (None, None));
        assert_eq!(
            m.timeouts, 1,
            "it does not try again after the first run hangs"
        );
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_missing_program_is_an_error() {
        assert!(measure(Path::new("/no/such/exe"), 1, Duration::from_secs(1)).is_err());
    }

    #[test]
    fn it_runs_in_an_empty_directory_with_closed_input() {
        let d = scratch("env");
        // Fails if there is anything in the directory or if stdin has data.
        let exe = script(
            &d,
            "env",
            "[ -z \"$(ls -A)\" ] && ! read -r x && exit 0; exit 9",
        );
        let m = measure(&exe, 1, Duration::from_secs(5)).unwrap();
        assert!(!m.nonzero_exit);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn only_executables_directly_in_the_bin_directories_are_runnable() {
        use std::os::unix::fs::PermissionsExt;
        let d = scratch("runnable");
        fs::create_dir_all(d.join("usr/bin/sub")).unwrap();
        fs::create_dir_all(d.join("usr/share")).unwrap();
        let exe = script(&d.join("usr/bin"), "tool", "exit 0");
        let plain = d.join("usr/bin/data");
        fs::write(&plain, "x").unwrap();
        fs::set_permissions(&plain, fs::Permissions::from_mode(0o644)).unwrap();
        std::os::unix::fs::symlink("tool", d.join("usr/bin/link")).unwrap();
        script(&d.join("usr/share"), "elsewhere", "exit 0");
        let files: Vec<String> = [
            "usr/",
            "usr/bin/",
            "usr/bin/tool",
            "usr/bin/data",
            "usr/bin/link",
            "usr/bin/sub/",
            "usr/bin/sub/deep",
            "usr/share/elsewhere",
            "usr/bin/missing",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(runnable(&files, &d), vec![exe]);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn the_store_appends_caps_and_reads_back_by_package() {
        let d = scratch("store");
        let path = d.join("benchmarks.jsonl");
        let rec = |pkg: &str, time| BenchRecord {
            time,
            package: pkg.into(),
            version: "1".into(),
            installed_size: 10,
            cores: 4,
            measurement: Measurement {
                exe: "/usr/bin/x".into(),
                size_bytes: 1,
                first_micros: Some(5),
                warm_micros: Some(3),
                runs: 5,
                max_rss_kib: 100,
                floor_rss_kib: 0,
                nonzero_exit: false,
                timeouts: 0,
            },
        };
        for t in 0..(KEEP_RECORDS as u64 + 5) {
            append_to(&path, &rec(if t % 2 == 0 { "a" } else { "b" }, t)).unwrap();
        }
        let all: Vec<BenchRecord> = read_from(&path);
        assert_eq!(all.len(), KEEP_RECORDS);
        assert_eq!(all[0].time, 5);
        assert!(all
            .iter()
            .filter(|r| r.package == "a")
            .all(|r| r.time % 2 == 0));
        let _ = fs::remove_dir_all(&d);
    }
}

#[cfg(test)]
mod compare_tests {
    use super::*;

    #[test]
    fn spread_is_the_median_distance_and_one_odd_run_does_not_move_it() {
        assert_eq!(spread_pct(&[100, 100, 100, 100]), 0.0);
        assert_eq!(spread_pct(&[100, 100, 100, 100, 1000]), 0.0);
        let s = spread_pct(&[90, 100, 110, 100, 100]);
        assert!(s <= 1.0, "{s}");
        assert_eq!(spread_pct(&[]), 0.0);
    }

    #[test]
    fn a_clear_difference_is_called_faster_or_slower() {
        let slow = [1000, 1010, 990, 1000, 1005];
        let fast = [800, 805, 795, 800, 802];
        let (a, b, faster, margin, outcome) = judge(&fast, &slow).unwrap();
        assert_eq!((a, b), (800, 1000));
        assert!(faster > 15.0 && margin < faster, "{faster} {margin}");
        assert_eq!(outcome, Outcome::Faster);
        let (_, _, slower, _, outcome) = judge(&slow, &fast).unwrap();
        assert!(slower < -15.0);
        assert_eq!(outcome, Outcome::Slower);
    }

    #[test]
    fn identical_runs_and_small_differences_are_no_difference() {
        let same = [1000, 1001, 999, 1000, 1000];
        assert_eq!(judge(&same, &same).unwrap().4, Outcome::Same);
        // 2 % faster is below the 3 % floor however steady the runs are
        let a = [980, 980, 980, 980, 980];
        let b = [1000, 1000, 1000, 1000, 1000];
        assert_eq!(judge(&a, &b).unwrap().4, Outcome::Same);
    }

    #[test]
    fn a_difference_inside_the_noise_is_not_called_one() {
        // runs vary by about 30 %: a 10 % gap in the medians is within twice that
        let official = [100, 140, 60, 120, 80, 100, 130];
        let installed = [90, 125, 55, 110, 70, 90, 115];
        let (_, _, faster, margin, outcome) = judge(&installed, &official).unwrap();
        assert!(faster > 0.0 && faster < margin, "{faster} {margin}");
        assert_eq!(outcome, Outcome::Same);
    }

    #[test]
    fn too_few_runs_or_a_zero_baseline_give_no_verdict() {
        assert!(judge(&[1, 2], &[1, 2, 3]).is_none());
        assert!(judge(&[1, 2, 3], &[]).is_none());
        assert!(judge(&[5, 5, 5], &[0, 0, 0]).is_none());
    }

    #[test]
    fn only_a_bare_program_name_can_be_swapped() {
        assert_eq!(first_program("rg pattern big.txt"), Some("rg"));
        assert_eq!(first_program("  rg-pcre2 -n x"), Some("rg-pcre2"));
        assert_eq!(first_program("/usr/bin/rg x"), None);
        assert_eq!(first_program("./rg x"), None);
        assert_eq!(first_program("FOO=1 rg x"), None);
        assert_eq!(first_program("$(rg) x"), None);
        assert_eq!(first_program(""), None);
    }

    #[test]
    fn the_official_directory_goes_in_front_of_path() {
        assert_eq!(
            path_with_front("/tmp/o/usr/bin:/tmp/o/usr/sbin", Some("/usr/bin:/bin")),
            "/tmp/o/usr/bin:/tmp/o/usr/sbin:/usr/bin:/bin"
        );
        assert_eq!(path_with_front("/tmp/o", None), "/tmp/o");
        assert_eq!(path_with_front("/tmp/o", Some("")), "/tmp/o");
    }

    fn comparison(package: &str, time: u64) -> Comparison {
        Comparison {
            time,
            package: package.into(),
            version: "1-1".into(),
            command: "x --y".into(),
            runs: 9,
            installed_micros: 900,
            official_micros: 1000,
            faster_pct: 10.0,
            margin_pct: 3.0,
            outcome: Outcome::Faster,
        }
    }

    #[test]
    fn comparisons_are_kept_newest_last_and_capped() {
        let dir = std::env::temp_dir().join(format!("emrac-cmp-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let file = dir.join("comparisons.jsonl");
        for t in 0..(KEEP_COMPARISONS as u64 + 5) {
            append_comparison_to(&file, &comparison(if t % 2 == 0 { "a" } else { "b" }, t))
                .unwrap();
        }
        let all: Vec<Comparison> = read_from(&file);
        assert_eq!(all.len(), KEEP_COMPARISONS);
        assert_eq!(all.last().unwrap().time, KEEP_COMPARISONS as u64 + 4);
        assert_eq!(all.first().unwrap().time, 5, "the oldest were dropped");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_side_that_goes_first_alternates_so_neither_always_runs_second() {
        let order: Vec<bool> = (0..8).map(official_first).collect();
        assert_eq!(order, [false, true, false, true, false, true, false, true]);
        // over any even number of runs each side goes first equally often
        assert_eq!(order.iter().filter(|b| **b).count(), 4);
    }

    #[test]
    fn a_comparison_runs_both_sides_alternately_and_counts_them() {
        let dir = std::env::temp_dir();
        let mut seen = Vec::new();
        let (a, b) = compare_runs(
            "true",
            "/nonexistent",
            &dir,
            4,
            Duration::from_secs(10),
            |i, n| seen.push((i, n)),
        )
        .unwrap();
        assert_eq!((a.len(), b.len()), (4, 4));
        assert_eq!(seen, vec![(0, 4), (1, 4), (2, 4), (3, 4)]);
    }

    #[test]
    fn the_official_side_really_gets_its_own_directory_in_front() {
        // a program that exists only in the "official" directory is found by the second
        // side and not the first, so the swap works and the installed side is untouched
        let root = std::env::temp_dir().join(format!("emrac-front-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let tool = root.join("emrac-only-official-tool");
        fs::write(&tool, "#!/bin/sh\nexit 0\n").unwrap();
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&tool, fs::Permissions::from_mode(0o755)).unwrap();
        let installed = shell_run(
            "emrac-only-official-tool",
            &root,
            None,
            Duration::from_secs(10),
        )
        .unwrap();
        assert!(
            installed.is_some_and(|r| !r.exit_ok),
            "not found on the normal PATH"
        );
        let official = shell_run(
            "emrac-only-official-tool",
            &root,
            Some(root.to_str().unwrap()),
            Duration::from_secs(10),
        )
        .unwrap();
        assert!(
            official.is_some_and(|r| r.exit_ok),
            "found with the directory in front"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_command_that_does_not_finish_is_an_error_not_a_number() {
        let dir = std::env::temp_dir();
        let err = compare_runs(
            "sleep 5",
            "/nonexistent",
            &dir,
            3,
            Duration::from_millis(150),
            |_, _| {},
        )
        .expect_err("must not finish");
        assert!(err.to_string().contains("did not finish"), "{err}");
    }
}
