//! `emrac emracfetch` (u32): emrac's logo beside what it knows, in the theme's
//! colours. Reads files only (no libalpm handle, no network), so it is quick.

use emrac_core::emracf::{self, Info, Logo};
use emrac_core::style::{render_line, Style};
use emrac_core::{Config, Error, Result};

fn read(path: &str) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

fn trimmed(path: &str) -> Option<String> {
    read(path)
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
}

/// `PRETTY_NAME` of `/etc/os-release`.
fn os_name() -> Option<String> {
    read("/etc/os-release")?.lines().find_map(|l| {
        l.strip_prefix("PRETTY_NAME=")
            .map(|v| v.trim_matches('"').to_string())
    })
}

/// The repositories `pacman.conf` enables: its `[sections]` but `[options]`.
fn repos() -> Vec<String> {
    read("/etc/pacman.conf")
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.strip_prefix('[')?.strip_suffix(']'))
        .filter(|n| *n != "options")
        .map(str::to_string)
        .collect()
}

fn cpu_model() -> Option<String> {
    read("/proc/cpuinfo")?.lines().find_map(|l| {
        let (k, v) = l.split_once(':')?;
        (k.trim() == "model name").then(|| clean_cpu(v))
    })
}

/// `Intel(R) Core(TM) Ultra 9 275HX` as `Intel Core Ultra 9 275HX`: no trademark
/// marks, no clock speed after an `@`, no doubled spaces.
fn clean_cpu(model: &str) -> String {
    let no_marks = model
        .replace("(R)", "")
        .replace("(TM)", "")
        .replace("(tm)", "");
    let no_clock = no_marks.split('@').next().unwrap_or(&no_marks);
    no_clock.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `(in use, in all)` in KiB, from `/proc/meminfo`.
fn memory() -> Option<(u64, u64)> {
    let text = read("/proc/meminfo")?;
    let get = |key: &str| -> Option<u64> {
        text.lines().find_map(|l| {
            l.strip_prefix(key)?
                .trim()
                .strip_suffix("kB")?
                .trim()
                .parse()
                .ok()
        })
    };
    let total = get("MemTotal:")?;
    Some((total.saturating_sub(get("MemAvailable:")?), total))
}

fn bwrap() -> Option<String> {
    std::env::var_os("PATH")?
        .to_string_lossy()
        .split(':')
        .map(|d| std::path::Path::new(d).join("bwrap"))
        .find(|p| p.is_file())
        .map(|p| p.display().to_string())
}

fn gather(config: &Config, st: &Style) -> Info {
    let db = emrac_core::status_gather::default_db_path();
    // what `emrac status` kept: not asked of libalpm here, so absent when it is stale
    let kept = emrac_core::status_gather::cached(&db);
    let extra = emrac_core::status_gather::extras();
    let animations = &config.clui.animations;
    Info {
        user: std::env::var("USER")
            .or_else(|_| std::env::var("LOGNAME"))
            .unwrap_or_else(|_| "user".into()),
        host: trimmed("/proc/sys/kernel/hostname").unwrap_or_else(|| "localhost".into()),
        emrac: emrac_core::source_built::installed("emrac").map(|i| i.version),
        binary_version: env!("CARGO_PKG_VERSION").to_string(),
        packages: std::fs::read_dir(db.join("local"))
            .ok()
            .map(|d| d.flatten().filter(|e| e.path().is_dir()).count()),
        behind: kept.map(|k| k.behind),
        orphans: kept.map(|k| k.orphans),
        repos: repos(),
        libalpm: emrac_core::libalpm_version().to_string(),
        transactions: extra.transactions,
        last_upgrade_days: extra
            .last_upgrade
            .map(|t| extra.now.saturating_sub(t) / 86_400),
        news_unread: extra.news_unread,
        holds: extra.holds,
        sandbox: bwrap(),
        os: os_name(),
        kernel: trimmed("/proc/sys/kernel/osrelease"),
        uptime_secs: trimmed("/proc/uptime")
            .and_then(|t| t.split_whitespace().next()?.parse::<f64>().ok())
            .map(|s| s as u64),
        shell: std::env::var("SHELL")
            .ok()
            .and_then(|s| s.rsplit('/').next().map(str::to_string)),
        terminal: std::env::var("TERM_PROGRAM")
            .ok()
            .or_else(|| std::env::var("TERM").ok()),
        cpu: cpu_model(),
        cores: std::thread::available_parallelism().map_or(0, |n| n.get()),
        memory: memory(),
        theme: format!(
            "{} \u{b7} {} \u{b7} animations {}",
            config.clui.theme,
            if st.glyphs().ok == "\u{2714}" {
                "unicode"
            } else {
                "ascii"
            },
            animations
        ),
        speed_ms: emrac_core::latency::so_far().as_secs_f64() * 1000.0,
    }
}

pub fn run(json: bool) -> Result<()> {
    let config = Config::load().unwrap_or_default();
    let ff = &config.emracf;
    let modules = emracf::parse_modules(&ff.modules).map_err(Error::Benchmark)?;
    let st = Style::stdout();
    let info = gather(&config, &st);
    let rows = emracf::rows(&info, &modules, &ff.title);

    if json {
        let items: Vec<serde_json::Value> = rows
            .iter()
            .filter_map(|r| match r {
                emracf::Row::Item { key, value, .. } => {
                    Some(serde_json::json!({ "key": key, "value": value }))
                }
                emracf::Row::Title(t) => Some(serde_json::json!({ "key": "title", "value": t })),
                _ => None,
            })
            .collect();
        println!(
            "{}",
            serde_json::to_string_pretty(&items).unwrap_or_default()
        );
        return Ok(());
    }

    let unicode = st.glyphs().ok == "\u{2714}";
    let lines = emracf::row_lines(
        &rows,
        st.glyphs().h,
        if unicode { "\u{2588}\u{2588}" } else { "##" },
    );
    let logo = emracf::choose_logo(
        Logo::parse(&ff.logo).unwrap_or(Logo::Full),
        &ff.logo_color,
        &lines,
        ff.gap,
        st.width,
    );
    println!();
    for line in emracf::compose(&logo, &lines, ff.gap, st.width) {
        println!("{}", render_line(&st, &line).trim_end());
    }
    println!();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cpu_name_loses_its_marks_and_its_clock() {
        assert_eq!(
            clean_cpu(" Intel(R) Core(TM) Ultra 9 275HX"),
            "Intel Core Ultra 9 275HX"
        );
        assert_eq!(
            clean_cpu("Intel(R) Core(TM) i7-8550U CPU @ 1.80GHz"),
            "Intel Core i7-8550U CPU"
        );
        assert_eq!(clean_cpu("AMD Ryzen 9  5950X"), "AMD Ryzen 9 5950X");
    }
}
