//! `emrac ghost` (u37): a shell in which a package and its missing dependencies appear
//! installed, and leave nothing behind. The unpacked packages are laid over `/usr`, `/etc` and
//! `/opt` with a bubblewrap overlay; the host and the pacman database are not touched.
//! See `docs/plan/r3/u37-ghost-install.md`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::{Error, Result};

/// The trees a package may put files in that a ghost shows. `/var` and the rest are the host's.
pub const OVERLAID: [&str; 3] = ["usr", "etc", "opt"];

/// The files a package carries about itself; they are not part of what it installs.
pub const METADATA: [&str; 5] = [".PKGINFO", ".BUILDINFO", ".MTREE", ".INSTALL", ".CHANGELOG"];

/// An unpacked set of packages in a scratch directory, removed when this is dropped.
pub struct Ghost {
    pub dir: PathBuf,
}

impl Ghost {
    /// A fresh directory under `~/.cache/emrac/ghost/`.
    pub fn new() -> Result<Ghost> {
        static COUNTER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let home = std::env::var("HOME").map_err(|_| Error::NoHomeDir)?;
        let dir = PathBuf::from(home).join(".cache/emrac/ghost").join(format!(
            "{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).map_err(|e| Error::Ghost(format!("{}: {e}", dir.display())))?;
        Ok(Ghost { dir })
    }
}

impl Drop for Ghost {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// `pacman-key --verify SIG FILE`: `true` for a good signature by a key of pacman's keyring,
/// `false` for a wrong or tampered file. `Err` when the tool cannot be run.
pub fn verify_signature(file: &Path, sig: &Path) -> Result<bool> {
    let status = Command::new("pacman-key")
        .arg("--verify")
        .arg(sig)
        .arg(file)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| Error::Ghost(format!("pacman-key: {e}")))?;
    Ok(status.success())
}

/// Unpacks a package file into `into`, without its metadata files.
pub fn unpack(package: &Path, into: &Path) -> Result<()> {
    let mut cmd = Command::new("bsdtar");
    cmd.arg("-xf").arg(package).arg("-C").arg(into);
    for name in METADATA {
        cmd.arg("--exclude").arg(name);
    }
    let out = cmd
        .stdin(Stdio::null())
        .output()
        .map_err(|e| Error::Ghost(format!("bsdtar: {e}")))?;
    if !out.status.success() {
        return Err(Error::Ghost(format!(
            "unpacking {} failed: {}",
            package.display(),
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    Ok(())
}

/// The `bwrap` arguments that lay each of `OVERLAID` that the unpacked packages have over the
/// host's directory of the same name: the host's first, the packages' last (the later layer wins
/// when both have a file), and a temporary layer on top for writes.
pub fn overlay_args(unpacked: &Path) -> Vec<String> {
    let mut args = Vec::new();
    for top in OVERLAID {
        let layer = unpacked.join(top);
        if layer.is_dir() {
            args.extend([
                "--overlay-src".to_string(),
                format!("/{top}"),
                "--overlay-src".to_string(),
                layer.display().to_string(),
                "--tmp-overlay".to_string(),
                format!("/{top}"),
            ]);
        }
    }
    args
}

/// The whole `bwrap` command line (without `bwrap` itself).
pub fn bwrap_args(unpacked: &Path, command: &[String]) -> Vec<String> {
    let mut args = vec!["--dev-bind".to_string(), "/".to_string(), "/".to_string()];
    args.extend(overlay_args(unpacked));
    args.push("--".to_string());
    args.extend(command.iter().cloned());
    args
}

/// The directories whose programs a package installs.
const PROGRAM_DIRS: [&str; 2] = ["usr/bin", "usr/sbin"];

/// A command line whose first word is the bare name of a program the ghost brings is run by that
/// program's absolute path in the overlay (`/usr/bin/rg`), so that another program of the same
/// name earlier on `PATH` (a copy in `~/.local/bin`, Homebrew's) does not answer for the package
/// that is being tried. Anything else is left as it is.
pub fn resolve_command(unpacked: &Path, command: &[String]) -> Vec<String> {
    let mut out = command.to_vec();
    if let Some(first) = command.first().filter(|w| !w.contains('/')) {
        for dir in PROGRAM_DIRS {
            if unpacked.join(dir).join(first).is_file() {
                out[0] = format!("/{dir}/{first}");
                break;
            }
        }
    }
    out
}

/// Programs the ghost brings that something earlier on `PATH` hides: `(program, the one that
/// answers instead)`. In a shell, typing the name runs the other one, exactly as a real install
/// would be shadowed, so it is worth saying.
pub fn shadowed(unpacked: &Path, path: &str) -> Vec<(String, PathBuf)> {
    let mut names: Vec<String> = Vec::new();
    for dir in PROGRAM_DIRS {
        if let Ok(entries) = fs::read_dir(unpacked.join(dir)) {
            for e in entries.flatten() {
                if e.path().is_file() {
                    names.push(e.file_name().to_string_lossy().into_owned());
                }
            }
        }
    }
    names.sort();
    names.dedup();
    let ours = |d: &str| matches!(d, "/usr/bin" | "/usr/sbin" | "/bin" | "/sbin");
    let mut out = Vec::new();
    for name in names {
        // walk PATH as the shell would: the ghost's program sits in the system directories, so
        // the first system directory is where it is found; anything that answers before that hides it
        for dir in path.split(':').filter(|d| !d.is_empty()) {
            if ours(dir.trim_end_matches('/')) {
                break;
            }
            let candidate = Path::new(dir).join(&name);
            if candidate.is_file() {
                out.push((name.clone(), candidate));
                break;
            }
        }
    }
    out
}

/// What to run when no command is given: the user's shell.
pub fn default_command(shell: Option<&str>) -> Vec<String> {
    vec![shell
        .filter(|s| !s.is_empty() && s.starts_with('/'))
        .unwrap_or("/bin/sh")
        .to_string()]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("emrac-ghost-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn only_the_directories_the_packages_have_are_overlaid_with_theirs_last() {
        let d = temp("overlay");
        fs::create_dir_all(d.join("usr/bin")).unwrap();
        fs::create_dir_all(d.join("opt")).unwrap();
        let args = overlay_args(&d);
        let usr = d.join("usr").display().to_string();
        let opt = d.join("opt").display().to_string();
        assert_eq!(
            args,
            [
                "--overlay-src",
                "/usr",
                "--overlay-src",
                &usr,
                "--tmp-overlay",
                "/usr",
                "--overlay-src",
                "/opt",
                "--overlay-src",
                &opt,
                "--tmp-overlay",
                "/opt",
            ]
        );
        assert!(
            !args.contains(&"/etc".to_string()),
            "no /etc in the packages, none overlaid"
        );
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn the_command_goes_after_a_double_dash_and_the_host_is_bound_first() {
        let d = temp("cmd");
        fs::create_dir_all(d.join("usr")).unwrap();
        let args = bwrap_args(&d, &["rg".into(), "--version".into()]);
        assert_eq!(&args[..3], ["--dev-bind", "/", "/"]);
        let dash = args.iter().position(|a| a == "--").unwrap();
        assert_eq!(&args[dash + 1..], ["rg", "--version"]);
        assert!(args[..dash].contains(&"--tmp-overlay".to_string()));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_program_the_ghost_brings_is_run_by_its_own_path_not_the_one_found_first_on_path() {
        let d = temp("resolve");
        fs::create_dir_all(d.join("usr/bin")).unwrap();
        fs::write(d.join("usr/bin/rg"), "x").unwrap();
        let cmd = |w: &[&str]| w.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            resolve_command(&d, &cmd(&["rg", "--version"])),
            ["/usr/bin/rg", "--version"]
        );
        // not one of the ghost's programs, or already a path: untouched
        assert_eq!(resolve_command(&d, &cmd(&["ls", "-l"])), ["ls", "-l"]);
        assert_eq!(resolve_command(&d, &cmd(&["./rg"])), ["./rg"]);
        assert_eq!(resolve_command(&d, &[]), Vec::<String>::new());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_program_hidden_by_an_earlier_path_entry_is_named_with_what_answers_instead() {
        let d = temp("shadow");
        fs::create_dir_all(d.join("usr/bin")).unwrap();
        fs::write(d.join("usr/bin/rg"), "x").unwrap();
        fs::write(d.join("usr/bin/rg-extra"), "x").unwrap();
        let other = temp("shadow-other");
        fs::write(other.join("rg"), "x").unwrap();
        let path = format!("{}:/usr/bin:/bin", other.display());
        let hidden = shadowed(&d, &path);
        assert_eq!(hidden, vec![("rg".to_string(), other.join("rg"))]);
        // with the system directories first nothing is hidden
        assert!(shadowed(&d, &format!("/usr/bin:{}", other.display())).is_empty());
        let _ = fs::remove_dir_all(&d);
        let _ = fs::remove_dir_all(&other);
    }

    #[test]
    fn without_a_command_the_shell_is_used_only_if_it_is_an_absolute_path() {
        assert_eq!(default_command(Some("/usr/bin/zsh")), ["/usr/bin/zsh"]);
        assert_eq!(default_command(Some("zsh")), ["/bin/sh"]);
        assert_eq!(default_command(Some("")), ["/bin/sh"]);
        assert_eq!(default_command(None), ["/bin/sh"]);
    }

    #[test]
    fn unpacking_keeps_the_files_and_their_executable_bit_and_leaves_the_metadata_out() {
        use std::os::unix::fs::PermissionsExt;
        let src = temp("pack");
        fs::create_dir_all(src.join("usr/bin")).unwrap();
        fs::write(src.join("usr/bin/tool"), "#!/bin/sh\necho hi\n").unwrap();
        fs::set_permissions(src.join("usr/bin/tool"), fs::Permissions::from_mode(0o755)).unwrap();
        fs::write(src.join(".PKGINFO"), "pkgname = x\n").unwrap();
        fs::write(src.join(".MTREE"), "x").unwrap();
        let tarball = src.join("x-1-1-any.pkg.tar");
        let made = Command::new("bsdtar")
            .arg("-cf")
            .arg(&tarball)
            .arg("-C")
            .arg(&src)
            .args([".PKGINFO", ".MTREE", "usr"])
            .status()
            .unwrap();
        assert!(made.success(), "bsdtar could not make the test package");
        let into = temp("unpacked");
        unpack(&tarball, &into).unwrap();
        let mode = fs::metadata(into.join("usr/bin/tool"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o111, 0o111, "executable bit kept: {mode:o}");
        assert!(!into.join(".PKGINFO").exists() && !into.join(".MTREE").exists());
        let _ = fs::remove_dir_all(&src);
        let _ = fs::remove_dir_all(&into);
    }

    #[test]
    fn a_file_that_is_not_a_package_is_an_error_not_an_empty_unpack() {
        let d = temp("bad");
        let bogus = d.join("nope.pkg.tar.zst");
        fs::write(&bogus, "not an archive").unwrap();
        let into = temp("bad-into");
        assert!(unpack(&bogus, &into).is_err());
        let _ = fs::remove_dir_all(&d);
        let _ = fs::remove_dir_all(&into);
    }

    #[test]
    fn a_ghost_directory_is_removed_when_it_is_dropped() {
        let dir;
        {
            let g = Ghost::new().unwrap();
            dir = g.dir.clone();
            fs::write(dir.join("x"), "x").unwrap();
            assert!(dir.is_dir());
        }
        assert!(!dir.exists());
    }

    #[test]
    fn a_wrong_or_missing_signature_does_not_verify() {
        let d = temp("sig");
        let f = d.join("f");
        let s = d.join("f.sig");
        fs::write(&f, "data").unwrap();
        fs::write(&s, "not a signature").unwrap();
        // either pacman-key says no, or it cannot be run here: never a success
        assert!(!verify_signature(&f, &s).unwrap_or(false));
        let _ = fs::remove_dir_all(&d);
    }
}
