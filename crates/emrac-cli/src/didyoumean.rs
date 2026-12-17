//! "Did you mean": a mistyped command or package name is offered back, corrected, and the same
//! command is run again on a yes. See `docs/plan/r4/u9-did-you-mean.md`.
//!
//! The correction chooses a word, never approves a change: the command runs again through its normal
//! path and asks what it always asks. Nothing is asked without a terminal, or with `--yes`, `--json`
//! or `--quiet`, where an automatic yes after a typo would run what the person did not type.

use emrac_core::suggest::closest;
use emrac_core::{say, say_err, Error, Voice};
use std::ffi::OsString;
use std::os::unix::process::CommandExt;

/// Whether this run may ask: a terminal on both ends, no flag that answers or silences questions, and
/// the person has not turned it off.
fn may_ask(args: &[OsString]) -> bool {
    if std::env::var_os("EMRAC_NO_SUGGEST").is_some_and(|v| !v.is_empty() && v != "0") {
        return false;
    }
    // SAFETY: isatty only reads a descriptor's kind.
    let tty = unsafe { libc::isatty(0) == 1 && libc::isatty(1) == 1 };
    tty && !args
        .iter()
        .skip(1)
        .any(|a| is_silencing_flag(&a.to_string_lossy()))
}

fn is_silencing_flag(a: &str) -> bool {
    if a == "--" {
        return false;
    }
    if let Some(long) = a.strip_prefix("--") {
        return matches!(long, "yes" | "json" | "quiet");
    }
    // a cluster of short flags such as `-yn`
    a.strip_prefix('-')
        .is_some_and(|short| !short.is_empty() && short.chars().any(|c| c == 'y' || c == 'q'))
}

/// `emrac` plus what was typed after it, for showing.
fn shown(args: &[OsString]) -> String {
    let mut s = String::from("emrac");
    for a in args.iter().skip(1) {
        s.push(' ');
        s.push_str(&a.to_string_lossy());
    }
    s
}

/// Runs the same program again with `args`, replacing this process. Only returns if that failed.
fn rerun(args: &[OsString]) {
    // the failure this run recorded is being dealt with
    emrac_core::oops::clear();
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let err = std::process::Command::new(exe)
        .args(args.iter().skip(1))
        .exec();
    say_err!(Voice::Warns, "couldn't run the corrected command: {err}");
}

/// The arguments with the first word equal to `from` replaced. `None` if it is not there as a whole word.
fn replaced(args: &[OsString], from: &str, to: &str) -> Option<Vec<OsString>> {
    let at = args.iter().skip(1).position(|a| a == from)? + 1;
    let mut out = args.to_vec();
    out[at] = OsString::from(to);
    Some(out)
}

/// Asks which of `choices` to take (one: yes or no; several: a number). `None` means none.
fn ask_which(what: &str, choices: &[String]) -> Option<usize> {
    if choices.len() == 1 {
        return crate::prompt::confirm(&format!("{what} `{}`?", choices[0])).then_some(0);
    }
    let list = choices
        .iter()
        .enumerate()
        .map(|(i, c)| format!("{}) {c}", i + 1))
        .collect::<Vec<_>>()
        .join("   ");
    let keys: String = (1..=choices.len())
        .map(|i| char::from_digit(i as u32, 10).unwrap_or('9'))
        .collect();
    let picked = crate::prompt::choose(
        &format!("{what} {list}  [1-{}, anything else: no]", choices.len()),
        &keys,
    )?;
    picked.to_digit(10).map(|d| d as usize - 1)
}

/// A mistyped command. Ends the run when the correction is accepted; otherwise returns and clap's own
/// message is printed as before.
pub(crate) fn offer_command(e: &clap::Error) {
    use clap::error::ContextKind;
    let args: Vec<OsString> = std::env::args_os().collect();
    let Some(word) = e.get(ContextKind::InvalidSubcommand).map(|v| v.to_string()) else {
        return;
    };
    // only the first word after the program name: a mistake in a nested command is clap's to explain
    if args.get(1).is_none_or(|a| *a != *word) {
        return;
    }
    let cmd = crate::cli::command_styled(&emrac_core::style::Style::stderr());
    let mut names: Vec<String> = Vec::new();
    for sc in cmd.get_subcommands().filter(|s| !s.is_hide_set()) {
        names.push(sc.get_name().to_string());
        names.extend(sc.get_all_aliases().map(str::to_string));
    }
    let found = closest(&word, names.iter().map(String::as_str), 3);
    let corrected: Vec<(String, Vec<OsString>)> = found
        .iter()
        .filter_map(|c| replaced(&args, &word, c).map(|a| (c.clone(), a)))
        .collect();
    if corrected.is_empty() || !may_ask(&args) {
        return;
    }
    eprintln!();
    let shown_all: Vec<String> = corrected
        .iter()
        .map(|(_, a)| format!("`{}`", shown(a)))
        .collect();
    let what = format!("'{word}' isn't a command. Run");
    let choices: Vec<String> = shown_all
        .iter()
        .map(|s| s.trim_matches('`').to_string())
        .collect();
    if let Some(i) = ask_which(&what, &choices) {
        rerun(&corrected[i].1);
    }
}

/// A mistyped package name, after the error saying it was not found was printed. Ends the run when the
/// correction is accepted; otherwise a plain line names the nearest, so a script's log has it too.
pub(crate) fn offer_package(err: &Error) {
    let Some((names, installed)) = err.missing_names() else {
        return;
    };
    let Some(word) = names.first().cloned() else {
        return;
    };
    // one word at a time: the first
    let pool = emrac_core::suggest::package_names(installed);
    let found = closest(&word, pool.iter().map(String::as_str), 3);
    if found.is_empty() {
        return;
    }
    let args: Vec<OsString> = std::env::args_os().collect();
    let corrected: Vec<Option<Vec<OsString>>> =
        found.iter().map(|c| replaced(&args, &word, c)).collect();
    if !may_ask(&args) || corrected.iter().any(Option::is_none) {
        say!(
            Voice::Notes,
            "did you mean {}?",
            found
                .iter()
                .map(|f| format!("'{f}'"))
                .collect::<Vec<_>>()
                .join(" or ")
        );
        return;
    }
    let corrected: Vec<Vec<OsString>> = corrected.into_iter().flatten().collect();
    if let Some(i) = ask_which("Did you mean", &found) {
        rerun(&corrected[i]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn os(v: &[&str]) -> Vec<OsString> {
        v.iter().map(OsString::from).collect()
    }

    #[test]
    fn flags_that_answer_or_silence_turn_the_question_off() {
        for f in ["--yes", "-y", "--json", "--quiet", "-q", "-yn", "-nq"] {
            assert!(is_silencing_flag(f), "{f}");
        }
        for f in ["--dry-run", "-n", "-v", "ripgrep", "--offline", "--", "-"] {
            assert!(!is_silencing_flag(f), "{f}");
        }
    }

    #[test]
    fn only_a_whole_word_is_replaced_and_only_once() {
        let a = os(&["emrac", "install", "ripgrpe", "ripgrpe"]);
        assert_eq!(
            replaced(&a, "ripgrpe", "ripgrep"),
            Some(os(&["emrac", "install", "ripgrep", "ripgrpe"]))
        );
        assert_eq!(replaced(&a, "ripgr", "x"), None);
        // the program name is never a candidate
        assert_eq!(replaced(&os(&["ripgrpe", "install"]), "ripgrpe", "x"), None);
    }

    #[test]
    fn what_is_shown_starts_with_emrac_not_the_path() {
        assert_eq!(
            shown(&os(&["/usr/bin/emrac", "install", "x"])),
            "emrac install x"
        );
    }
}
