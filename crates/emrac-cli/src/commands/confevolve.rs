//! `emrac confevolve` (u39): settings an installed package's version removed or renamed.
//! See `docs/plan/r3/u39-config-migration.md`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use emrac_core::confevolve::{self, Finding, Kind};
use emrac_core::style::{defang, Role, Style};
use emrac_core::{Error, Result, Sources};

use crate::prompt;

pub fn run(
    sources: &Sources,
    apply: bool,
    revert: Option<&Path>,
    json: bool,
    yes: bool,
) -> Result<()> {
    if let Some(file) = revert {
        confevolve::revert(file)?;
        println!("Put back {} as it was before the rewrite.", file.display());
        return Ok(());
    }
    let home = PathBuf::from(std::env::var("HOME").map_err(|_| Error::NoHomeDir)?);
    let rules = confevolve::load(&home)?;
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
                    "kind": format!("{:?}", f.rule.kind).to_lowercase(),
                    "to": f.rule.to, "note": defang(&f.rule.note), "link": f.rule.link,
                })
            })
            .collect();
        println!("{}", serde_json::to_string_pretty(&items).unwrap());
        return Ok(());
    }
    let st = Style::stdout();
    if found.is_empty() {
        println!(
            "Nothing found: no setting in the files {} migration rules name is one an installed version removed or renamed.",
            rules.len()
        );
        return Ok(());
    }
    for f in &found {
        let what = match f.rule.kind {
            Kind::Removed => "removed".to_string(),
            Kind::Renamed => format!("renamed to {}", f.rule.to.as_deref().unwrap_or("?")),
            Kind::Judgement => "changed".to_string(),
        };
        println!(
            "{}:{}  {}",
            f.file.display(),
            f.line,
            st.paint(Role::Warn, &defang(&f.text))
        );
        println!(
            "    {} {what} in {} {}: {}",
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
        .filter(|f| f.rule.kind == Kind::Renamed)
        .collect();
    if !apply {
        println!(
            "\n{} finding(s), {} of them mechanical renames. Nothing was changed; `emrac confevolve --apply` rewrites the renames.",
            found.len(),
            mechanical.len()
        );
        return Ok(());
    }
    rewrite(&mechanical, yes)
}

fn rewrite(mechanical: &[&Finding], yes: bool) -> Result<()> {
    if mechanical.is_empty() {
        println!(
            "\nNothing to rewrite: removals and changes that need judgement are never rewritten."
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
        let mut text = fs::read_to_string(file)
            .map_err(|e| Error::Confevolve(format!("{}: {e}", file.display())))?;
        println!("\n{}:", file.display());
        for f in &items {
            println!("  line {}: {}", f.line, defang(&f.text));
        }
        for f in &items {
            let to = f.rule.to.as_deref().unwrap_or(&f.rule.key);
            text = confevolve::rename_key(&text, &f.rule.key, to).0;
        }
        if !yes && !prompt::confirm("Rewrite it (a copy is kept)?") {
            println!("Left alone.");
            continue;
        }
        confevolve::write_with_backup(file, &text)?;
        println!(
            "Rewritten. The copy is {}; `emrac confevolve --revert {}` puts it back.",
            confevolve::backup_path(file).display(),
            file.display()
        );
    }
    Ok(())
}
