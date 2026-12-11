//! `emrac perfmark` (u30): measuring emrac itself. Each command is run several
//! times as its own process; the child writes the figures of the timing line
//! (u28) to a file, so what is measured is emrac's own time and not what it
//! waited for. Only commands that read are run, offline.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;

use emrac_core::latency::memory;
use emrac_core::perfmark::{self, Change, ChildTiming, Measured, Report, Run};
use emrac_core::style::{Column, Role, Seg, Style, Table};
use emrac_core::{say, Error, Result, Voice};

/// The warm-up lasts at least this long, however few runs were asked for.
const WARM_FOR: std::time::Duration = std::time::Duration::from_millis(150);
/// And never more than this many runs.
const MAX_WARMUP: usize = 60;

/// A progress line that is only redrawn between runs, from this thread. The
/// animated spinner of the other commands wakes a thread every few milliseconds, and
/// a benchmark must not disturb what it measures: the figures got scattered slow
/// runs while it turned.
struct Progress {
    on: bool,
    began: Instant,
}

impl Progress {
    fn new() -> Self {
        use std::io::IsTerminal;
        Progress {
            on: std::io::stderr().is_terminal(),
            began: Instant::now(),
        }
    }

    fn label(&self, text: &str) {
        if self.on {
            let _ = write!(std::io::stderr(), "\r\x1b[2K{text}");
            let _ = std::io::stderr().flush();
        }
    }

    fn finish(self, text: &str) {
        if self.on {
            let st = Style::stderr();
            let _ = write!(std::io::stderr(), "\r\x1b[2K");
            eprintln!(
                "{} {text} {}",
                st.paint(Role::Ok, st.glyphs().ok),
                st.paint(
                    Role::Dim,
                    &format!("in {:.1} s", self.began.elapsed().as_secs_f64())
                )
            );
        }
    }
}

pub struct Args<'a> {
    pub list: bool,
    pub runs: usize,
    pub warmup: usize,
    pub full: bool,
    pub save: Option<&'a str>,
    pub against: Option<&'a str>,
    pub cmd: &'a [String],
    pub json: bool,
}

fn fail(msg: impl Into<String>) -> Error {
    Error::Benchmark(msg.into())
}

/// One run of `args` as a process: its own figures from the child, the wall time
/// from here.
fn once(exe: &Path, args: &[String], slot: usize) -> std::result::Result<Run, String> {
    let file: PathBuf =
        std::env::temp_dir().join(format!("emrac-perfmark-{}-{slot}.json", std::process::id()));
    let _ = std::fs::remove_file(&file);
    let began = Instant::now();
    let out = Command::new(exe)
        .args(perfmark::child_args(args))
        .env("EMRAC_TIMING_FILE", &file)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("could not start emrac: {e}"))?;
    let wall_ms = began.elapsed().as_secs_f64() * 1000.0;
    let timing = std::fs::read_to_string(&file)
        .ok()
        .and_then(|t| serde_json::from_str::<ChildTiming>(&t).ok());
    let _ = std::fs::remove_file(&file);
    if !out.status.success() {
        let said = String::from_utf8_lossy(&out.stderr);
        let first = said
            .lines()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("it failed without saying why");
        return Err(format!(
            "exit status {}: {}",
            out.status.code().unwrap_or(-1),
            first.trim()
        ));
    }
    let t = timing.ok_or("it did not report its timing")?;
    Ok(Run {
        own_ms: t.own_ms,
        cpu_ms: t.cpu_ms,
        peak_kib: t.peak_kib,
        wall_ms,
    })
}

fn measure(
    exe: &Path,
    args: &[String],
    runs: usize,
    warmup: usize,
    progress: &Progress,
    position: &str,
) -> Measured {
    let label = args.join(" ");
    let mut m = Measured {
        label: label.clone(),
        runs: Vec::new(),
        failure: None,
    };
    // The warm-up is at least `warmup` runs and at least WARM_FOR long: a command that
    // takes a millisecond does not get the processor out of its low clock in two runs,
    // and the first counted runs would be slower than the rest.
    let began = Instant::now();
    let mut warmed = 0usize;
    while warmed < warmup || (began.elapsed() < WARM_FOR && warmed < MAX_WARMUP) {
        progress.label(&format!("{position}  {label}  warm-up {}", warmed + 1));
        if let Err(why) = once(exe, args, warmed) {
            m.failure = Some(why);
            return m;
        }
        warmed += 1;
    }
    for i in 0..runs {
        progress.label(&format!("{position}  {label}  run {}/{runs}", i + 1));
        match once(exe, args, warmed + i) {
            Ok(run) => m.runs.push(run),
            Err(why) => {
                m.failure = Some(why);
                break;
            }
        }
    }
    m
}

fn cores() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get())
}

fn change_cell(change: Change) -> Vec<Seg> {
    match change {
        Change::Same => vec![Seg::new("same".to_string(), Role::Dim)],
        Change::Faster(p) => vec![Seg::new(format!("{p:.0} % faster"), Role::Ok)],
        Change::Slower(p) => vec![Seg::new(format!("{p:.0} % slower"), Role::Warn)],
    }
}

fn table(st: &Style, report: &Report, base: Option<&Report>) -> String {
    // a short command is never cut; a long one is, before a column is dropped
    let long = report.commands.iter().any(|m| m.label.chars().count() > 26);
    let name = if long {
        Column::new("command").flex().keep(9)
    } else {
        Column::new("command").keep(9)
    };
    let mut cols = vec![
        name,
        Column::new("median").right().keep(9),
        Column::new("total").right().keep(6),
        Column::new("fastest").right().keep(5),
        Column::new("p95").right().keep(4),
        Column::new("cpu").right().keep(3),
        Column::new("memory").right().keep(3),
        Column::new("runs").keep(2),
    ];
    if base.is_some() {
        cols.push(Column::new("against saved").keep(7));
    }
    let mut t = Table::new(cols);
    let glyphs = st.glyphs().spark;
    for m in &report.commands {
        let (Some(own), Some(cpu)) = (m.own(), m.cpu()) else {
            t.row(vec![
                vec![Seg::new(m.label.clone(), Role::Package)],
                vec![Seg::new(
                    m.failure.clone().unwrap_or_else(|| "no runs".into()),
                    Role::Problem,
                )],
            ]);
            continue;
        };
        let owns: Vec<f64> = m.runs.iter().map(|r| r.own_ms).collect();
        let mut row = vec![
            vec![Seg::new(m.label.clone(), Role::Package)],
            vec![Seg::new(perfmark::ms_text(own.median), Role::Accent)],
            vec![Seg::new(
                m.wall()
                    .map_or(String::new(), |w| perfmark::ms_text(w.median)),
                Role::Dim,
            )],
            vec![Seg::new(perfmark::ms_text(own.min), Role::Dim)],
            vec![Seg::new(perfmark::ms_text(own.p95), Role::Dim)],
            vec![Seg::new(perfmark::ms_text(cpu.median), Role::Dim)],
            vec![Seg::new(memory(m.peak_kib()), Role::Size)],
            vec![Seg::new(perfmark::spark(&owns, glyphs), Role::Brand)],
        ];
        if let Some(base) = base {
            let before = base.commands.iter().find(|b| b.label == m.label);
            row.push(
                match before.and_then(|b| b.own().map(|s| (s.median, s.stddev))) {
                    Some((median, spread)) => change_cell(perfmark::compare(
                        median,
                        own.median,
                        spread.max(own.stddev),
                    )),
                    None => vec![Seg::new("not saved".to_string(), Role::Dim)],
                },
            );
        }
        let mut notes = Vec::new();
        if perfmark::steadiness(&owns) == "noisy" {
            notes.push(vec![Seg::new(
                format!(
                    "{} noisy: the runs went from {} to {}; run it again, or with more --runs",
                    st.glyphs().warn,
                    perfmark::ms_text(own.min),
                    perfmark::ms_text(own.max)
                ),
                Role::Warn,
            )]);
        } else {
            let slow = perfmark::slow_runs(&owns);
            if !slow.is_empty() {
                let worst = slow.iter().cloned().fold(0.0, f64::max);
                notes.push(vec![Seg::new(
                    format!(
                        "{} slower run{} ({}): the median is not moved by {}",
                        st.glyphs().note,
                        if slow.len() == 1 { "" } else { "s" },
                        perfmark::ms_text(worst),
                        if slow.len() == 1 { "it" } else { "them" }
                    ),
                    Role::Dim,
                )]);
            }
        }
        if let Some(why) = &m.failure {
            notes.push(vec![Seg::new(
                format!(
                    "{} stopped after {} run(s): {why}",
                    st.glyphs().problem,
                    m.runs.len()
                ),
                Role::Problem,
            )]);
        }
        t.row_with_notes(row, notes);
    }
    t.render(st, st.width)
}

/// Where saved runs are kept: `perf.dir`, or `emrac-perf/` in emrac's own directory.
fn perf_dir() -> Result<PathBuf> {
    let home = std::env::var("HOME").map_err(|_| Error::NoDataDir)?;
    let config = emrac_core::Config::load().unwrap_or_default();
    Ok(perfmark::perf_dir(&config.perf.dir, &home))
}

fn read_report(name: &str, dir: &Path) -> Result<Report> {
    let path = perfmark::saved_path(name, dir);
    let text = std::fs::read_to_string(&path).map_err(|e| {
        fail(format!(
            "couldn't read the saved benchmark {}: {e} (`emrac perfmark --list` says what is kept in {})",
            path.display(),
            dir.display()
        ))
    })?;
    serde_json::from_str(&text).map_err(|e| {
        fail(format!(
            "{} is not a benchmark saved by `emrac perfmark --save` ({e})",
            path.display()
        ))
    })
}

/// What is in the directory, newest first.
fn saved(dir: &Path) -> Vec<(String, Report)> {
    let mut found: Vec<(String, Report)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            if path.extension()? != "json" {
                return None;
            }
            let name = path.file_stem()?.to_string_lossy().into_owned();
            let report = serde_json::from_str(&std::fs::read_to_string(&path).ok()?).ok()?;
            Some((name, report))
        })
        .collect();
    found.sort_by(|a, b| b.1.at.cmp(&a.1.at).then(a.0.cmp(&b.0)));
    found
}

fn list(dir: &Path, json: bool) -> Result<()> {
    let found = saved(dir);
    if json {
        let rows: Vec<serde_json::Value> = found
            .iter()
            .map(|(name, r)| {
                serde_json::json!({
                    "name": name, "path": dir.join(format!("{name}.json")), "at": r.at,
                    "emrac": r.emrac, "runs": r.runs, "commands": r.commands.len()
                })
            })
            .collect();
        println!(
            "{}",
            serde_json::to_string_pretty(&rows).unwrap_or_default()
        );
        return Ok(());
    }
    if found.is_empty() {
        say!(
            Voice::Notes,
            "nothing is saved yet; `emrac perfmark --save NAME` keeps a run in {}.",
            dir.display()
        );
        return Ok(());
    }
    let st = Style::stdout();
    let mut t = Table::new(vec![
        Column::new("name").keep(9),
        Column::new("saved").keep(7),
        Column::new("emrac").keep(5),
        Column::new("commands").right().keep(4),
        Column::new("runs each").right().keep(3),
    ]);
    for (name, r) in &found {
        t.row(vec![
            vec![Seg::new(name.clone(), Role::Package)],
            vec![Seg::new(emrac_core::format_utc_date(r.at), Role::Dim)],
            vec![Seg::new(r.emrac.clone(), Role::Version)],
            vec![Seg::new(r.commands.len().to_string(), Role::Dim)],
            vec![Seg::new(r.runs.to_string(), Role::Dim)],
        ]);
    }
    print!("{}", t.render(&st, st.width));
    println!(
        "{}",
        st.paint(
            Role::Dim,
            &format!(
                "kept in {}; `--against NAME` compares a run with one of these.",
                dir.display()
            )
        )
    );
    Ok(())
}

pub fn run(a: &Args) -> Result<()> {
    let dir = perf_dir()?;
    if a.list {
        return list(&dir, a.json);
    }
    if !(1..=200).contains(&a.runs) {
        return Err(fail("--runs is from 1 to 200"));
    }
    if a.warmup > 20 {
        return Err(fail("--warmup is at most 20"));
    }
    let suite: Vec<Vec<String>> = if a.cmd.is_empty() {
        perfmark::default_suite(a.full)
    } else {
        vec![a.cmd.to_vec()]
    };
    for cmd in &suite {
        perfmark::allowed(cmd).map_err(fail)?;
    }
    if let Some(name) = a.save {
        if !name.contains('/') {
            perfmark::valid_name(name).map_err(fail)?;
        }
    }
    let base = a.against.map(|n| read_report(n, &dir)).transpose()?;
    let exe =
        std::env::current_exe().map_err(|e| fail(format!("couldn't find emrac itself: {e}")))?;

    let progress = Progress::new();
    let total = suite.len();
    let measured: Vec<Measured> = suite
        .iter()
        .enumerate()
        .map(|(i, cmd)| {
            measure(
                &exe,
                cmd,
                a.runs,
                a.warmup,
                &progress,
                &format!("{}/{total}", i + 1),
            )
        })
        .collect();
    progress.finish(&format!(
        "measured {} command{}",
        total,
        if total == 1 { "" } else { "s" }
    ));

    let report = Report {
        emrac: env!("CARGO_PKG_VERSION").to_string(),
        at: emrac_core::journal::unix_now(),
        runs: a.runs,
        warmup: a.warmup,
        cores: cores(),
        commands: measured,
    };

    if a.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&report).unwrap_or_default()
        );
    } else {
        let st = Style::stdout();
        println!(
            "{}  {} run{} after {} warm-up{} each \u{b7} emrac {} \u{b7} {} core{} \u{b7} read only, offline",
            st.paint(Role::Brand, "perfmark"),
            report.runs,
            if report.runs == 1 { "" } else { "s" },
            report.warmup,
            if report.warmup == 1 { "" } else { "s" },
            report.emrac,
            report.cores,
            if report.cores == 1 { "" } else { "s" },
        );
        println!();
        print!("{}", table(&st, &report, base.as_ref()));
        println!();
        let dim = |t: &str| println!("{}", st.paint(Role::Dim, t));
        dim(
            "median is emrac's own time (waiting is left out); total and cpu include the start-up.",
        );
        dim("runs: each run, fastest to slowest.");
        if base.is_none() {
            dim("`--save NAME` keeps this run; `--against NAME` compares a later one with it.");
        }
    }

    if let Some(name) = a.save {
        let path = perfmark::saved_path(name, &dir);
        let text = serde_json::to_string_pretty(&report).unwrap_or_default();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| fail(format!("couldn't make {}: {e}", parent.display())))?;
        }
        std::fs::write(&path, text)
            .map_err(|e| fail(format!("couldn't save {}: {e}", path.display())))?;
        if !a.json {
            say!(
                Voice::Confirms,
                "saved as {}; `emrac perfmark --against {name}` compares a later run with it.",
                path.display()
            );
        }
    }
    let failed = report
        .commands
        .iter()
        .filter(|m| m.failure.is_some())
        .count();
    if failed > 0 {
        return Err(fail(format!(
            "{failed} command{} could not be measured (above)",
            if failed == 1 { "" } else { "s" }
        )));
    }
    Ok(())
}
