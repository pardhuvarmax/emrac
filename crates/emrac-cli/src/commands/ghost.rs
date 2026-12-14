//! `emrac ghost` (u37): try packages without installing them.

use std::process::Command;

use emrac_core::ghost::{self, Ghost};
use emrac_core::style::{Activity, Role, Style};
use emrac_core::{Error, Result, Sources};

use crate::output::human_size;
use crate::prompt;

pub fn run(
    sources: &Sources,
    pkgs: &[String],
    command: &[String],
    offline: bool,
    dry_run: bool,
    yes: bool,
) -> Result<()> {
    let plan = sources.ghost_plan(pkgs, offline)?;
    let st = Style::stdout();
    println!(
        "A shell where {} installed:",
        if plan.packages.len() == 1 {
            "this package appears"
        } else {
            "these packages appear"
        }
    );
    for p in &plan.packages {
        let note = if p.explicit { "" } else { "  (a dependency)" };
        println!(
            "  {} {}{}",
            st.paint(Role::Package, &p.name),
            st.paint(Role::Version, &p.version),
            st.paint(Role::Dim, note)
        );
    }
    println!(
        "  download {}, unpacked {}",
        st.paint(Role::Size, &human_size(plan.total_download_size)),
        st.paint(
            Role::Size,
            &human_size(plan.total_installed_size_delta.max(0) as u64)
        )
    );
    println!(
        "Nothing is installed or recorded, and everything is gone when the shell ends. Their programs run as you, with your whole session."
    );
    if dry_run {
        println!("Dry run: nothing was fetched or run.");
        return Ok(());
    }
    if !yes && !prompt::confirm("Open it?") {
        println!("Nothing was done.");
        return Ok(());
    }

    // before anything is downloaded: can this kernel do what ghost needs?
    if let Some(problem) = ghost::diagnose(&ghost::kernel_facts()) {
        explain(&problem);
        return Err(Error::Ghost(
            "nothing was downloaded, installed or changed; run it again once that is fixed".into(),
        ));
    }

    let ghost = Ghost::new()?;
    let activity = Activity::progress("getting the packages", plan.packages.len());
    for (i, p) in plan.packages.iter().enumerate() {
        activity.set(i, &format!("{} {}", p.name, p.version));
        let step = sources
            .ghost_file(p, offline)
            .and_then(|file| ghost::unpack(&file, &ghost.dir));
        if let Err(e) = step {
            activity.fail(&format!("could not get {}", p.name));
            return Err(e);
        }
    }
    activity.finish(&format!("unpacked {} package(s)", plan.packages.len()));

    let shell = std::env::var("SHELL").ok();
    let interactive = command.is_empty();
    let command = if interactive {
        ghost::default_command(shell.as_deref())
    } else {
        ghost::resolve_command(&ghost.dir, command)
    };
    if interactive {
        println!("In the ghost. Leave it with `exit`; everything in it is then gone.");
        for (name, other) in ghost::shadowed(&ghost.dir, &std::env::var("PATH").unwrap_or_default())
        {
            println!(
                "{}: typing `{name}` runs {}, which comes first on your PATH; use /usr/bin/{name} for the ghost's.",
                st.paint(Role::Warn, "note"),
                other.display()
            );
        }
    }
    let names: Vec<&str> = plan.packages.iter().map(|p| p.name.as_str()).collect();
    let status = Command::new("bwrap")
        .args(ghost::bwrap_args(&ghost.dir, &command))
        .env("EMRAC_GHOST", names.join(" "))
        .status()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                Error::Ghost("bubblewrap (`bwrap`) is needed for this and was not found".into())
            } else {
                Error::Ghost(format!("bwrap: {e}"))
            }
        });
    // the directory goes whether the command worked or not, before the process ends
    drop(ghost);
    let status = status?;
    println!("Left the ghost: nothing was installed, and what it unpacked is gone.");
    if !status.success() {
        std::process::exit(status.code().unwrap_or(1));
    }
    Ok(())
}

/// Words wrapped to `width`, every line after the first indented by `hang`.
fn wrap(text: &str, width: usize, hang: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let room = if lines.is_empty() {
            width
        } else {
            width.saturating_sub(hang)
        };
        if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > room {
            lines.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// The colored explanation of why ghost cannot run here, on standard error.
fn explain(p: &ghost::Problem) {
    let st = Style::stderr();
    emrac_core::say_err!(emrac_core::Voice::Found, "{}.", p.headline);
    let label_w = p
        .facts
        .iter()
        .map(|(l, _)| l.chars().count())
        .max()
        .unwrap_or(0)
        .max("What to do".len());
    let text_w = 78usize.saturating_sub(label_w + 4);
    eprintln!();
    for (label, text) in &p.facts {
        let value_role = if *label == "Why" {
            Role::Plain
        } else {
            Role::Version
        };
        for (i, l) in wrap(text, text_w, 0).iter().enumerate() {
            let head = if i == 0 {
                st.paint(Role::Heading, &format!("{label:<label_w$}"))
            } else {
                " ".repeat(label_w)
            };
            eprintln!("  {head}  {}", st.paint(value_role, l));
        }
    }
    eprintln!();
    eprintln!("  {}", st.paint(Role::Heading, "What to do"));
    for (n, fix) in p.fixes.iter().enumerate() {
        let lines = wrap(fix, 78usize.saturating_sub(6), 0);
        for (i, l) in lines.iter().enumerate() {
            let num = if i == 0 {
                format!("{}.", n + 1)
            } else {
                "  ".to_string()
            };
            eprintln!(
                "    {} {}",
                st.paint(Role::Ok, &num),
                st.paint(Role::Command, l)
            );
        }
    }
    eprintln!();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_wrapped_at_the_width_and_keeps_every_word() {
        let t = "the overlay filesystem is a kernel module and its modules were removed when the package was updated";
        let lines = wrap(t, 30, 0);
        assert!(lines.iter().all(|l| l.chars().count() <= 30), "{lines:?}");
        assert_eq!(lines.join(" "), t);
        assert_eq!(wrap("", 30, 0), Vec::<String>::new());
        assert_eq!(
            wrap("averyveryverylongwordthatdoesnotfitanywhere ok", 10, 0).len(),
            2
        );
    }
}
