//! `emrac capsule` (u38): an environment as a recipe of exact packages, rebuilt as a private root
//! without root and entered with no network. See `docs/plan/r3/u38-environment-capsule.md`.

use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

use emrac_core::capsule::{self, Recipe};
use emrac_core::style::{Activity, Role, Style};
use emrac_core::{Error, Result, Sources};

use crate::prompt;

pub fn create(sources: &Sources, file: &Path, pkgs: &[String], json: bool) -> Result<()> {
    if file.exists() {
        return Err(Error::Capsule(format!(
            "{} exists already; choose another name (nothing was overwritten)",
            file.display()
        )));
    }
    let recipe = sources.capsule_recipe(pkgs)?;
    recipe.write(file)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&recipe).unwrap());
        return Ok(());
    }
    let known = recipe
        .packages
        .iter()
        .filter(|p| p.sha256.is_some())
        .count();
    println!(
        "Wrote {}: {} packages (what {} need, as installed), capsule {}.",
        file.display(),
        recipe.packages.len(),
        pkgs.join(", "),
        recipe.id()
    );
    println!(
        "Checksums known for {known} of them; the others are checked by their signatures only. Open it with `emrac capsule enter {}`.",
        file.display()
    );
    Ok(())
}

fn read_valid(file: &Path) -> Result<Recipe> {
    let recipe = Recipe::read(file)?;
    recipe.validate(std::env::consts::ARCH)?;
    Ok(recipe)
}

pub fn show(file: &Path, json: bool) -> Result<()> {
    let recipe = read_valid(file)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&recipe).unwrap());
        return Ok(());
    }
    let st = Style::stdout();
    let root = capsule::root_dir(&recipe.id())?;
    println!(
        "Capsule {} ({}, written {}): {} packages, {}.",
        recipe.id(),
        recipe.arch,
        recipe.created,
        recipe.packages.len(),
        if capsule::is_built(&root) {
            "built on this machine"
        } else {
            "not built here yet"
        }
    );
    if let Some(note) = &recipe.note {
        println!("Note: {note}");
    }
    for p in &recipe.packages {
        let sum = if p.sha256.is_some() {
            "checksum".to_string()
        } else {
            st.paint(Role::Dim, "no checksum")
        };
        println!(
            "  {} {}  {}  {sum}",
            st.paint(Role::Package, &p.name),
            st.paint(Role::Version, &p.version),
            st.paint(Role::Dim, &p.repo),
        );
    }
    Ok(())
}

pub fn remove(file: &Path) -> Result<()> {
    let recipe = read_valid(file)?;
    let root = capsule::root_dir(&recipe.id())?;
    let dir = root.parent().map(Path::to_path_buf).unwrap_or(root);
    if dir.exists() {
        fs::remove_dir_all(&dir).map_err(|e| Error::Capsule(format!("{}: {e}", dir.display())))?;
        println!("Removed what was built for capsule {}.", recipe.id());
    } else {
        println!("Nothing was built for capsule {}.", recipe.id());
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn enter(
    sources: &Sources,
    file: &Path,
    command: &[String],
    net: bool,
    rw: bool,
    rebuild: bool,
    offline: bool,
    yes: bool,
) -> Result<()> {
    let recipe = read_valid(file)?;
    let id = recipe.id();
    let root = capsule::root_dir(&id)?;
    let dir = root
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| root.clone());
    if rebuild && dir.exists() {
        fs::remove_dir_all(&dir).map_err(|e| Error::Capsule(format!("{}: {e}", dir.display())))?;
    }
    if !capsule::is_built(&root) {
        let st = Style::stdout();
        println!(
            "Capsule {id}: {} packages, built into a private root the first time:",
            recipe.packages.len()
        );
        for p in &recipe.packages {
            println!(
                "  {} {}  {}",
                st.paint(Role::Package, &p.name),
                st.paint(Role::Version, &p.version),
                st.paint(Role::Dim, &p.repo)
            );
        }
        println!(
            "These are the recipe's choices, not yours: check that you trust where it came from."
        );
        if !yes && !prompt::confirm("Build it?") {
            println!("Nothing was done.");
            return Ok(());
        }
        build(sources, &recipe, &dir, &root, offline)?;
    }
    let cwd = std::env::current_dir()
        .map_err(|e| Error::Capsule(format!("the current directory: {e}")))?;
    let command =
        if command.is_empty() {
            match capsule::default_shell(&root) {
                Some(shell) => vec![shell],
                None => return Err(Error::Capsule(
                    "this capsule has no shell (no bash or sh in it): give a command after `--`"
                        .into(),
                )),
            }
        } else {
            command.to_vec()
        };
    println!(
        "In capsule {id}: {}, the current directory at /work ({}), the root read-only. Leave with `exit`.",
        if net { "the network is on" } else { "no network" },
        if rw { "writable" } else { "read-only" }
    );
    let status = Command::new("bwrap")
        .args(capsule::enter_args(&root, &cwd, net, rw, &command))
        .env("EMRAC_CAPSULE", &id)
        .status()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                Error::Capsule("bubblewrap (`bwrap`) is needed for this and was not found".into())
            } else {
                Error::Capsule(format!("bwrap: {e}"))
            }
        })?;
    if !status.success() {
        std::process::exit(status.code().unwrap_or(1));
    }
    Ok(())
}

/// Gets the files, then one `pacman -U` of them into `root`, in a user namespace. A failure takes
/// the half-built directory away.
fn build(sources: &Sources, recipe: &Recipe, dir: &Path, root: &Path, offline: bool) -> Result<()> {
    let result = (|| -> Result<()> {
        fs::create_dir_all(root.join("var/lib/pacman"))
            .map_err(|e| Error::Capsule(format!("{}: {e}", root.display())))?;
        let hooks = dir.join("hooks");
        fs::create_dir_all(&hooks)
            .map_err(|e| Error::Capsule(format!("{}: {e}", hooks.display())))?;
        let conf = dir.join("pacman.conf");
        fs::write(&conf, capsule::pacman_conf())
            .map_err(|e| Error::Capsule(format!("{}: {e}", conf.display())))?;
        let activity = Activity::progress("getting the packages", recipe.packages.len());
        let files = match sources.capsule_files(recipe, offline, |i, what| activity.set(i, what)) {
            Ok(f) => {
                activity.finish(&format!("have {} package files", f.len()));
                f
            }
            Err(e) => {
                activity.fail("could not get the packages");
                return Err(e);
            }
        };
        let activity = Activity::spinner("building the root");
        let out = Command::new("bwrap")
            .args(capsule::build_args(root, &conf, &hooks, &files))
            .stdin(Stdio::null())
            .output()
            .map_err(|e| Error::Capsule(format!("bwrap: {e}")))?;
        if !out.status.success() {
            activity.fail("pacman could not build the root");
            let err = String::from_utf8_lossy(&out.stderr);
            let tail: Vec<&str> = err.lines().rev().take(6).collect();
            return Err(Error::Capsule(format!(
                "building the root failed: {}",
                tail.into_iter().rev().collect::<Vec<_>>().join(" | ")
            )));
        }
        // mount points for the shell: the root is mounted read-only
        for d in ["work", "tmp", "run", "dev", "proc", "etc"] {
            fs::create_dir_all(root.join(d)).map_err(|e| Error::Capsule(format!("{d}: {e}")))?;
        }
        let resolv = root.join("etc/resolv.conf");
        if !resolv.exists() {
            fs::write(&resolv, "").map_err(|e| Error::Capsule(format!("resolv.conf: {e}")))?;
        }
        fs::write(root.join(capsule::ROOT_MARKER), recipe.id())
            .map_err(|e| Error::Capsule(format!("the marker: {e}")))?;
        activity.finish("built the root");
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(dir);
    }
    result
}
