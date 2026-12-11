//! `emrac status` (u27): what needs your attention, from what is already on
//! this machine. Read only; no network and no root.

use emrac_core::status::{self, Facts, Row};
use emrac_core::{format_utc_date, say, Result, Sources, Voice};

use crate::output::human_size;

pub fn run(sources: &Sources, all: bool, short: bool, json: bool) -> Result<()> {
    show(&sources.status_facts(), all, short, json)
}

/// What is shown once the facts are known (u31: they come without a libalpm
/// handle when pacman has not changed its databases since they were last read).
pub fn show(facts: &Facts, all: bool, short: bool, json: bool) -> Result<()> {
    if short {
        let line = status::short(facts);
        if !line.is_empty() {
            println!("{line}");
        }
        return Ok(());
    }
    let rows = status::rows(facts, &human_size, &format_utc_date);
    if json {
        let shown: Vec<&Row> = rows.iter().filter(|r| all || r.attention).collect();
        println!(
            "{}",
            serde_json::to_string_pretty(&shown).unwrap_or_default()
        );
        return Ok(());
    }
    let attention = rows.iter().filter(|r| r.attention).count();
    let width = rows.iter().map(|r| r.key.len()).max().unwrap_or(0);
    for r in rows.iter().filter(|r| all || r.attention) {
        println!("  {:<width$}  {}", r.key, r.text);
    }
    // the last upgrade is context: it is shown with the rest only under --all
    if attention == 0 {
        say!(
            Voice::Confirms,
            "nothing needs your attention (from what is on this machine; `emrac doctor` looks further)."
        );
    } else if !all {
        println!();
        say!(
            Voice::Notes,
            "this is from the databases as they are, without the network; `emrac upgrade --dry-run` is the fresh view."
        );
    }
    Ok(())
}
