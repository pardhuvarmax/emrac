//! `emrac benchmark` (u9): what an installed package costs to start.

use emrac_core::benchmark::{self, BenchRecord, Measurement};
use emrac_core::style::{Activity, Role, Style};
use emrac_core::{format_utc_date, Error, Result, Sources};

use crate::prompt;

fn micros(us: u64) -> String {
    if us < 1_000 {
        format!("{us} \u{b5}s")
    } else if us < 1_000_000 {
        format!("{:.1} ms", us as f64 / 1_000.0)
    } else {
        format!("{:.2} s", us as f64 / 1_000_000.0)
    }
}

fn kib(k: u64) -> String {
    if k < 1024 {
        format!("{k} KiB")
    } else {
        format!("{:.1} MiB", k as f64 / 1024.0)
    }
}

fn line(m: &Measurement) -> String {
    let mut s = format!(
        "  {:<28} size {:<9}",
        m.exe,
        crate::output::human_size(m.size_bytes)
    );
    match (m.first_micros, m.warm_micros) {
        (Some(f), Some(w)) => s.push_str(&format!(
            " first run {:<9} warm {:<9}",
            micros(f),
            micros(w)
        )),
        (Some(f), None) => s.push_str(&format!(" first run {:<9}", micros(f))),
        _ => s.push_str(" did not finish"),
    }
    match m.real_rss_kib() {
        Some(k) => s.push_str(&format!(" memory {}", kib(k))),
        None if m.max_rss_kib > 0 => s.push_str(" memory small"),
        None => {}
    }
    if m.timeouts > 0 && m.first_micros.is_some() {
        s.push_str(&format!(" ({} run(s) timed out)", m.timeouts));
    }
    if m.nonzero_exit {
        s.push_str(" [exit status not 0]");
    }
    s
}

/// What the command line asked for.
pub struct Args<'a> {
    pub pkg: &'a str,
    pub exe: Option<&'a str>,
    pub runs: Option<u32>,
    pub show_history: bool,
    pub cmd: Option<&'a str>,
    pub against_official: bool,
    pub offline: bool,
}

/// The installed build against the repository's, on a command line the user chose
/// (`docs/plan/r3/u36-measure-flags.md`).
fn compare(sources: &Sources, a: &Args, yes: bool, json: bool) -> Result<()> {
    let pkg = a.pkg;
    let cmd = a.cmd.unwrap_or_default();
    let program = benchmark::first_program(cmd).ok_or_else(|| {
        Error::Benchmark(
            "the command line must start with the bare name of one of the package's programs (for example `rg PATTERN file`): that is what is swapped for the repository's build".into(),
        )
    })?;
    let runs = a.runs.unwrap_or(benchmark::COMPARE_RUNS);
    if !(benchmark::COMPARE_MIN_RUNS..=benchmark::MAX_RUNS).contains(&runs) {
        return Err(Error::Benchmark(format!(
            "--runs must be between {} and {} for a comparison",
            benchmark::COMPARE_MIN_RUNS,
            benchmark::MAX_RUNS
        )));
    }
    let targets = sources.benchmark_targets(pkg)?;
    if !targets
        .executables
        .iter()
        .any(|p| p.file_name().is_some_and(|f| f == program))
    {
        return Err(Error::Benchmark(format!(
            "{pkg} has no program called '{program}' in /usr/bin or /usr/sbin"
        )));
    }
    let activity = Activity::spinner("finding the repository's build");
    let official = match sources.official_build(pkg, a.offline) {
        Ok(o) => {
            activity.finish(&format!("have the repository's {pkg} {}", o.version));
            o
        }
        Err(e) => {
            activity.fail("could not get the repository's build");
            return Err(e);
        }
    };
    if !json {
        println!(
            "This runs `{cmd}` {} times on the installed {pkg} and {} times on the repository's build of the same version, alternately, as you, in this directory, with its output discarded.",
            runs + 1,
            runs + 1
        );
        println!("Running a package's program executes its code.");
    }
    if !yes && !prompt::confirm_default_no("Run them?") {
        println!("Nothing was run.");
        return Ok(());
    }
    let cwd = std::env::current_dir()
        .map_err(|e| Error::Benchmark(format!("the current directory: {e}")))?;
    let activity = Activity::progress("timing both builds", runs as usize);
    let timed = benchmark::compare_runs(
        cmd,
        &official.path_front,
        &cwd,
        runs,
        benchmark::COMPARE_LIMIT,
        |i, _| activity.set(i as usize, cmd),
    );
    let (installed, repo) = match timed {
        Ok(t) => {
            activity.finish("timed both builds");
            t
        }
        Err(e) => {
            activity.fail("the comparison did not finish");
            return Err(e);
        }
    };
    let (inst_us, repo_us, faster, margin, outcome) = benchmark::judge(&installed, &repo)
        .ok_or_else(|| Error::Benchmark("too few runs finished to say anything".into()))?;
    let record = benchmark::Comparison {
        time: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs()),
        package: pkg.to_string(),
        version: official.version.clone(),
        command: cmd.to_string(),
        runs,
        installed_micros: inst_us,
        official_micros: repo_us,
        faster_pct: faster,
        margin_pct: margin,
        outcome,
    };
    benchmark::record_comparison(&record)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&record).unwrap());
        return Ok(());
    }
    let st = Style::stdout();
    println!();
    println!(
        "{pkg} {}, on `{cmd}` ({runs} timed runs each, alternating):",
        record.version
    );
    println!("  installed (built here)   {:<10} median", micros(inst_us));
    println!("  repository's binary      {:<10} median", micros(repo_us));
    let (role, word) = match outcome {
        benchmark::Outcome::Faster => (Role::Ok, format!("{faster:.1} % faster")),
        benchmark::Outcome::Slower => (Role::Warn, format!("{:.1} % slower", -faster)),
        benchmark::Outcome::Same => (Role::Dim, "no difference beyond the noise".to_string()),
    };
    println!(
        "  difference               {} (the noise margin is \u{b1}{margin:.1} %)",
        st.paint(role, &word)
    );
    println!();
    println!(
        "The margin is the larger of {:.0} % and twice the runs' own spread. This says how your flags did on this command, on this machine, now; another workload can differ. `emrac recommend {pkg}` uses it in place of its guess about your flags.",
        benchmark::MIN_EFFECT_PCT
    );
    Ok(())
}

pub fn run(sources: &Sources, a: Args, yes: bool, json: bool) -> Result<()> {
    let (pkg, exe, show_history) = (a.pkg, a.exe, a.show_history);
    if a.against_official {
        return compare(sources, &a, yes, json);
    }
    let runs = a.runs.unwrap_or(benchmark::DEFAULT_RUNS);
    if show_history {
        let records = benchmark::history(pkg);
        if json {
            println!("{}", serde_json::to_string_pretty(&records).unwrap());
            return Ok(());
        }
        if records.is_empty() {
            println!("No benchmark of {pkg} yet. Run `emrac benchmark {pkg}`.");
        }
        for r in &records {
            println!(
                "{} {} {}",
                format_utc_date(r.time),
                r.version,
                line(&r.measurement).trim_start()
            );
        }
        for c in benchmark::comparisons(pkg) {
            let verdict = match c.outcome {
                benchmark::Outcome::Faster => format!("{:.1} % faster", c.faster_pct),
                benchmark::Outcome::Slower => format!("{:.1} % slower", -c.faster_pct),
                benchmark::Outcome::Same => "no difference beyond the noise".to_string(),
            };
            println!(
                "{} {} against the repository's binary on `{}`: {verdict} (\u{b1}{:.1} %, {} runs)",
                format_utc_date(c.time),
                c.version,
                c.command,
                c.margin_pct,
                c.runs
            );
        }
        return Ok(());
    }
    if runs == 0 || runs > benchmark::MAX_RUNS {
        return Err(Error::Benchmark(format!(
            "--runs must be between 1 and {}",
            benchmark::MAX_RUNS
        )));
    }
    let targets = sources.benchmark_targets(pkg)?;
    let mut chosen = targets.executables.clone();
    if let Some(name) = exe {
        chosen.retain(|p| p.file_name().is_some_and(|f| f == name));
        if chosen.is_empty() {
            return Err(Error::Benchmark(format!(
                "{pkg} has no executable called '{name}' in /usr/bin or /usr/sbin"
            )));
        }
    }
    if chosen.is_empty() {
        return Err(Error::Benchmark(format!(
            "{pkg} installs no program in /usr/bin or /usr/sbin, so there is nothing to start"
        )));
    }
    if !json {
        println!(
            "This runs `<program> --version` {} times for each of these, as you:",
            runs + 1
        );
        for p in &chosen {
            println!("  {}", p.display());
        }
        println!("Running a package's program executes its code.");
    }
    if !yes && !prompt::confirm_default_no("Run them?") {
        println!("Nothing was run.");
        return Ok(());
    }
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get() as u32);
    let mut records = Vec::new();
    let activity = Activity::progress("running the programs", chosen.len());
    for (i, path) in chosen.iter().enumerate() {
        activity.set(i, &path.display().to_string());
        let measurement = benchmark::measure(path, runs, benchmark::RUN_LIMIT)?;
        let record = BenchRecord {
            time: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs()),
            package: pkg.to_string(),
            version: targets.version.clone(),
            installed_size: targets.installed_size,
            cores,
            measurement,
        };
        benchmark::record(&record)?;
        records.push(record);
    }
    activity.finish(&format!("measured {} program(s)", records.len()));
    if json {
        println!("{}", serde_json::to_string_pretty(&records).unwrap());
        return Ok(());
    }
    println!();
    println!(
        "{pkg} {} (installed size {})",
        targets.version,
        crate::output::human_size(targets.installed_size)
    );
    let st = Style::stdout();
    if st.fancy {
        print!("{}", crate::view::benchmark_view(&st, &records));
    } else {
        for r in &records {
            println!("{}", line(&r.measurement));
        }
    }
    println!();
    println!(
        "First run is the first start after this command began, not an empty cache; warm is the median of the \
         later runs. {} cores. \"Memory small\" means the peak is not above what any program started this way \
         shows (the size of emrac itself, about {} KiB), so it is not measured more finely. This is the cost of starting the program with `--version`, not of a workload.",
        cores,
        records.first().map_or(0, |r| r.measurement.floor_rss_kib)
    );
    Ok(())
}
