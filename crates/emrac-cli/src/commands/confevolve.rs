//! `emrac confevolve` (u39): settings an installed package's version removed or renamed.
//! See `docs/plan/r3/u39-config-migration.md`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use emrac_core::confevolve::{self, Finding, Kind};
use emrac_core::style::{defang, Role, Style};
use emrac_core::{Error, Result, Sources};

use crate::prompt;

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Fetches the signed feed, for `--update` and for `self sync`.
pub fn update_feed(offline: bool, json: bool) -> Result<()> {
    if offline {
        return Err(Error::Confevolve(
            "--offline is set and the rules feed is on the network; nothing was fetched".into(),
        ));
    }
    let cfg = emrac_core::Config::load()?.self_service.effective();
    let (stored, unchanged) = emrac_core::confeed::update(&cfg, unix_now())?;
    if json {
        println!(
            "{}",
            serde_json::json!({"serial": stored.serial, "signed_by": stored.signed_by, "unchanged": unchanged})
        );
    } else if unchanged {
        println!(
            "The rules feed is current (serial {}, signed by {}).",
            stored.serial, stored.signed_by
        );
    } else {
        println!(
            "Rules feed updated to serial {} (signed by {}).",
            stored.serial, stored.signed_by
        );
    }
    Ok(())
}

pub struct Options<'a> {
    pub apply: bool,
    pub revert: Option<&'a Path>,
    pub update: bool,
    pub log: bool,
    pub offline: bool,
    pub json: bool,
    pub yes: bool,
}

pub fn run(sources: &Sources, o: Options) -> Result<()> {
    let Options {
        apply,
        revert,
        update,
        log: show_log,
        offline,
        json,
        yes,
    } = o;
    if update {
        return update_feed(offline, json);
    }
    let home = PathBuf::from(std::env::var("HOME").map_err(|_| Error::NoHomeDir)?);
    let log = confevolve::log_path(&home);
    if show_log {
        let records = confevolve::read_log(&log);
        if json {
            println!("{}", serde_json::to_string_pretty(&records).unwrap());
        } else if records.is_empty() {
            println!("emrac has not rewritten any of your config files.");
        }
        for r in records.iter().filter(|_| !json) {
            println!(
                "{}  {}  {}{}",
                r.id,
                r.action,
                r.file,
                if r.keys.is_empty() {
                    String::new()
                } else {
                    format!("  ({})", r.keys.join(", "))
                }
            );
        }
        return Ok(());
    }
    if let Some(file) = revert {
        let rec = confevolve::revert(file, &log, unix_now())?;
        println!(
            "Put back {} as it was before the rewrite ({} in the log).",
            file.display(),
            rec.id
        );
        return Ok(());
    }
    let (mut rules, mut verifiers) = confevolve::load_all(&home)?;
    // the signed feed, when a trusted key is set; a feed that does not verify is not used
    let cfg = emrac_core::Config::load()
        .map(|c| c.self_service.effective())
        .unwrap_or_default();
    let mut feed_note = None;
    if !cfg.signing_key.trim().is_empty() {
        match emrac_core::confeed::load(&cfg) {
            Ok(Some(feed)) => {
                for r in feed.rules {
                    if !rules.contains(&r) {
                        rules.push(r);
                    }
                }
                for v in feed.verifiers {
                    if !verifiers.contains(&v) {
                        verifiers.push(v);
                    }
                }
            }
            Ok(None) => {}
            Err(e) => feed_note = Some(e.to_string()),
        }
    }
    let checks = confevolve::check_all(&verifiers, &home, &|p| sources.installed_version(p));
    let found = confevolve::scan(&rules, &home, &|p| sources.installed_version(p), &|path| {
        fs::read_to_string(path).ok()
    });
    if json {
        let items: Vec<serde_json::Value> = found
            .iter()
            .map(|f| {
                serde_json::json!({
                    "package": f.rule.package, "since": f.rule.since, "file": f.file,
                    "line": f.line, "text": defang(&f.text), "key": f.rule.key,
                    "section": f.section, "value": defang(&f.value),
                    "kind": format!("{:?}", f.rule.kind).to_lowercase(),
                    "to": f.rule.to, "to_value": new_value(f).map(|v| defang(&v)),
                    "note": defang(&f.rule.note), "link": f.rule.link,
                })
            })
            .chain(checks.iter().flat_map(|c| {
                c.lines.iter().map(move |l| {
                    serde_json::json!({
                        "kind": "check", "package": c.package, "file": c.file, "text": defang(l),
                    })
                })
            }))
            .collect();
        println!("{}", serde_json::to_string_pretty(&items).unwrap());
        return Ok(());
    }
    let st = Style::stdout();
    if let Some(why) = &feed_note {
        println!("{}: {why}", st.paint(Role::Warn, "note"));
    }
    if !verifiers.is_empty() && !confevolve::sandbox_available() {
        println!(
            "{}: the programs' own checks were skipped because bubblewrap (`bwrap`) is not installed or cannot start here; they run only inside it, read-only and with no network.",
            st.paint(Role::Warn, "note")
        );
    }
    for c in &checks {
        println!(
            "{} says about {}:",
            st.paint(Role::Package, &c.package),
            c.file.display()
        );
        for l in &c.lines {
            println!("  {}", st.paint(Role::Warn, &defang(l)));
        }
    }
    if found.is_empty() {
        if checks.is_empty() {
            if confevolve::sandbox_available() {
                println!(
                    "Nothing found: {} migration rules and {} program checks cover your files, and none of them reports a setting an installed version removed or renamed.",
                    rules.len(),
                    verifiers.len()
                );
            } else {
                println!(
                    "Nothing found by the {} migration rules; the program checks did not run, so that says nothing about what they would report.",
                    rules.len()
                );
            }
        } else {
            println!(
                "\nThe lines above are the programs' own words; emrac rewrites nothing from them."
            );
        }
        return Ok(());
    }
    for f in &found {
        let what = match f.rule.kind {
            Kind::Removed => "removed".to_string(),
            Kind::Renamed => format!("renamed to {}", f.rule.to.as_deref().unwrap_or("?")),
            Kind::Value => format!(
                "is now written {} where it was {}",
                new_value(f)
                    .map(|v| defang(&v))
                    .unwrap_or_else(|| "?".into()),
                defang(&f.value)
            ),
            Kind::Judgement => "changed".to_string(),
        };
        println!(
            "{}:{}  {}",
            f.file.display(),
            f.line,
            st.paint(Role::Warn, &defang(&f.text))
        );
        let place = if f.section.is_empty() {
            String::new()
        } else {
            format!(" (in {})", defang(&f.section))
        };
        println!(
            "    {}{place} {what} in {} {}: {}",
            st.paint(Role::Package, &f.rule.key),
            f.rule.package,
            st.paint(Role::Version, &f.rule.since),
            defang(&f.rule.note)
        );
        if let Some(link) = &f.rule.link {
            println!("    {}", st.paint(Role::Dim, &defang(link)));
        }
    }
    let mechanical: Vec<&Finding> = found
        .iter()
        .filter(|f| matches!(f.rule.kind, Kind::Renamed | Kind::Value))
        .collect();
    if !apply {
        println!(
            "\n{} finding(s), {} of them mechanical (a rename or a value written differently). Nothing was changed; `emrac confevolve --apply` rewrites those.",
            found.len(),
            mechanical.len()
        );
        return Ok(());
    }
    rewrite(&mechanical, &log, yes)
}

fn rewrite(mechanical: &[&Finding], log: &Path, yes: bool) -> Result<()> {
    let st = Style::stdout();
    if mechanical.is_empty() {
        println!(
            "\nNothing to rewrite: removals and changes that need judgement are never rewritten; only renames and value changes are."
        );
        return Ok(());
    }
    let mut by_file: BTreeMap<&Path, Vec<&Finding>> = BTreeMap::new();
    for f in mechanical {
        by_file.entry(f.file.as_path()).or_default().push(f);
    }
    for (file, items) in by_file {
        let writable = fs::OpenOptions::new().write(true).open(file).is_ok();
        if !writable {
            println!(
                "\n{}: not writable by you (needs root); left alone.",
                file.display()
            );
            continue;
        }
        let text = fs::read_to_string(file)
            .map_err(|e| Error::Confevolve(format!("{}: {e}", file.display())))?;
        let applied = confevolve::apply_findings(&text, &items);
        println!("\n{}:", file.display());
        for (line, before, after) in &applied.changed {
            println!("  line {line}:");
            println!("    {} {}", st.paint(Role::Removed, "-"), defang(before));
            println!("    {} {}", st.paint(Role::Added, "+"), defang(after));
        }
        for line in &applied.skipped {
            println!(
                "  line {line}: {} is not the setting that was found any more (the file changed, or another rule changed that line); left alone.",
                st.paint(Role::Warn, "skipped:")
            );
        }
        if applied.changed.is_empty() {
            println!("Nothing to write.");
            continue;
        }
        if !yes && !prompt::confirm("Rewrite it (a copy is kept)?") {
            println!("Left alone.");
            continue;
        }
        let keys: Vec<String> = items
            .iter()
            .filter(|f| applied.changed.iter().any(|(l, _, _)| *l == f.line))
            .map(|f| match f.rule.kind {
                Kind::Value => format!(
                    "{}: {} -> {}",
                    f.rule.key,
                    f.value,
                    new_value(f).unwrap_or_default()
                ),
                _ => f.rule.key.clone(),
            })
            .collect();
        confevolve::rewrite(file, &applied.text, &keys, log, unix_now())?;
        println!(
            "Rewritten. The copy is {}; `emrac confevolve --revert {}` puts it back.",
            confevolve::backup_path(file).display(),
            file.display()
        );
    }
    Ok(())
}

/// What a value rule says the finding's value is now.
fn new_value(f: &Finding) -> Option<String> {
    f.rule.value_map.as_ref()?.get(&f.value).cloned()
}
