//! `emrac perfmark` (u30): measuring emrac itself. Each command is run several
//! times as its own process; the child writes the figures of the timing line
//! (u28) to a file, so what is measured is emrac's own time and not what it
//! waited for. Only commands that read are run, offline.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;

use emrac_core::latency::memory;
use emrac_core::perfmark::{self, Change, ChildTiming, Measured, Report, Run};
use emrac_core::style::{Activity, Column, Role, Seg, Style, Table};
use emrac_core::{say, Error, Result, Voice};

pub struct Args<'a> {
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
    activity: &Activity,
    position: &str,
) -> Measured {
    let label = args.join(" ");
    let mut m = Measured {
        label: label.clone(),
        runs: Vec::new(),
        failure: None,
    };
    for i in 0..warmup + runs {
        let phase = if i < warmup {
            format!("warm-up {}/{warmup}", i + 1)
        } else {
            format!("run {}/{runs}", i - warmup + 1)
        };
        activity.label(&format!("{position}  {label}  {phase}"));
        match once(exe, args, i) {
            Ok(run) if i >= warmup => m.runs.push(run),
            Ok(_) => {}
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
        if perfmark::steadiness(&own) == "noisy" {
            notes.push(vec![Seg::new(
                format!(
                    "{} {}: the runs went from {} to {}; run it again, or with more --runs",
                    st.glyphs().warn,
                    "noisy",
                    perfmark::ms_text(own.min),
                    perfmark::ms_text(own.max)
                ),
                Role::Warn,
            )]);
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

fn read_report(path: &str) -> Result<Report> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| fail(format!("couldn't read the saved benchmark {path}: {e}")))?;
    serde_json::from_str(&text).map_err(|e| {
        fail(format!(
            "{path} is not a benchmark saved by `emrac perfmark --save` ({e})"
        ))
    })
}

pub fn run(a: &Args) -> Result<()> {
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
    let base = a.against.map(read_report).transpose()?;
    let exe =
        std::env::current_exe().map_err(|e| fail(format!("couldn't find emrac itself: {e}")))?;

    let activity = Activity::spinner("starting");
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
                &activity,
                &format!("{}/{total}", i + 1),
            )
        })
        .collect();
    activity.finish(&format!(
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
        dim("median is emrac's own time (waiting is left out); total adds the start-up.");
        dim("runs: each run, fastest to slowest.");
        if base.is_none() {
            dim("`--save FILE` keeps this; `--against FILE` compares a later run with it.");
        }
    }

    if let Some(path) = a.save {
        let text = serde_json::to_string_pretty(&report).unwrap_or_default();
        std::fs::write(path, text).map_err(|e| fail(format!("couldn't save {path}: {e}")))?;
        if !a.json {
            say!(Voice::Confirms, "saved to {path}");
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
