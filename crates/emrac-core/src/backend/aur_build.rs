use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::error::{Error, Result};
use crate::sandbox::{self, Limits, Outcome, SandboxSpec};

/// How an AUR build is run.
#[derive(Debug, Clone, Copy)]
pub struct BuildOptions {
    /// Run the build steps in bubblewrap (the default).
    pub sandbox: bool,
    /// Give the sandboxed build network access.
    pub allow_network: bool,
    /// Memory, process, tmpfs and time limits for the sandboxed steps.
    pub limits: Limits,
    /// Let pacman (through `makepkg -s`) ask its own questions when it
    /// installs build dependencies, instead of taking `--noconfirm` defaults.
    pub interactive: bool,
    /// Build again even if a package file for this version already exists
    /// (`emrac rebuild`): the old file was made against older libraries.
    pub force: bool,
    /// How long this build usually takes here (`emrac::eta`), shown beside the
    /// clock and refined as it runs.
    pub expected_secs: Option<u64>,
}

impl Default for BuildOptions {
    fn default() -> Self {
        Self {
            sandbox: true,
            allow_network: false,
            limits: Limits::default(),
            interactive: false,
            force: false,
            expected_secs: None,
        }
    }
}

fn failed(phase: &str, status: &std::process::ExitStatus, hint: &str) -> Error {
    Error::BuildFailed {
        phase: phase.to_string(),
        status: status.to_string(),
        hint: hint.to_string(),
    }
}

/// makepkg's exit status for "this package was already built".
const MAKEPKG_ALREADY_BUILT: i32 = 13;

fn l_is_empty(p: &Path) -> bool {
    p.as_os_str().is_empty()
}

/// What `AurBuildBackend::sync` found when checking a package's cached AUR
/// git checkout against upstream.
pub enum AurSyncOutcome {
    /// No local checkout existed yet; one was just cloned fresh.
    FirstClone,
    /// A checkout already existed and upstream has no new commits.
    UpToDate,
    /// A checkout already existed and upstream has moved on. The local
    /// checkout has *not* been advanced yet — call `advance` once the
    /// caller decides to proceed.
    Changed { diff: String, new_pkgbuild: String },
}

/// How a build is shown: in emrac's style (the phases of makepkg with a clock, the
/// compiler chatter folded into one live line, errors at once, the whole output
/// in a log) or as it comes (`clui.builds = "native"`, not a terminal, `--json`).
struct Look {
    st: crate::style::Style,
    log: Option<(PathBuf, std::fs::File)>,
}

impl Look {
    /// `None` when the build should simply own the terminal. `needs_tty_input`:
    /// the step may ask questions (the dependency step), so input must be a terminal.
    fn new(pkg: &str, needs_tty_input: bool) -> Option<Look> {
        let st = crate::style::Style::stdout();
        if !st.fancy
            || crate::Config::load().is_ok_and(|c| c.clui.builds == "native")
            || (needs_tty_input && unsafe { libc::isatty(0) } != 1)
        {
            return None;
        }
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let log = crate::build_ui::log_dir().and_then(|d| crate::build_ui::new_log(&d, pkg, now));
        Some(Look { st, log })
    }

    fn screen(&self) -> crate::build_ui::BuildScreen {
        crate::build_ui::BuildScreen::new(self.st)
    }

    fn logged<'a>(
        &self,
        screen: &'a mut crate::build_ui::BuildScreen,
    ) -> crate::build_ui::Logged<'a> {
        crate::build_ui::Logged {
            inner: screen,
            log: self.log.as_ref().and_then(|(_, f)| f.try_clone().ok()),
        }
    }

    /// Said when a step failed: the last lines of the build and where the log is.
    fn report_failure(&self, screen: &crate::build_ui::BuildScreen) {
        let log = self.log.as_ref().map(|(p, _)| p.as_path());
        eprint!("{}", screen.failure_report(log));
    }
}

/// Builds AUR packages via `git` + `makepkg` — the only module that shells
/// out to either. Each package gets its own persistent checkout under
/// `~/.cache/emrac/build/<pkg>`, reused across runs so repeat builds only
/// need to review what changed rather than the whole PKGBUILD again.
pub struct AurBuildBackend;

impl AurBuildBackend {
    pub fn new() -> Self {
        Self
    }

    /// Clones the package fresh, or fetches and reports whether upstream has
    /// moved since the last sync. Never mutates an existing checkout.
    pub fn sync(&self, pkg: &str) -> Result<AurSyncOutcome> {
        let dir = self.build_dir(pkg)?;

        if !dir.exists() {
            if let Some(parent) = dir.parent() {
                fs::create_dir_all(parent).map_err(|source| Error::Io {
                    context: format!(
                        "couldn't create the build cache directory '{}'",
                        parent.display()
                    ),
                    source,
                })?;
            }

            // A split package shares its base's repo: clone that once and
            // point this package's directory at it.
            let base = super::AurBackend::new()
                .package_base(pkg)?
                .unwrap_or_else(|| pkg.to_string());
            if base != pkg {
                let base_dir = self.build_dir(&base)?;
                if !base_dir.exists() {
                    let url = format!("https://aur.archlinux.org/{base}.git");
                    self.git(None, &["clone", &url, &base_dir.to_string_lossy()])?;
                }
                link_to_base(&dir, &base)?;
                return Ok(AurSyncOutcome::FirstClone);
            }

            let url = format!("https://aur.archlinux.org/{pkg}.git");
            self.git(None, &["clone", &url, &dir.to_string_lossy()])?;
            return Ok(AurSyncOutcome::FirstClone);
        }

        self.git(Some(&dir), &["fetch", "origin"])?;

        let head = self.git_output(Some(&dir), &["rev-parse", "HEAD"])?;
        let fetch_head = self.git_output(Some(&dir), &["rev-parse", "FETCH_HEAD"])?;

        if head == fetch_head {
            return Ok(AurSyncOutcome::UpToDate);
        }

        // no external diff program and no text conversion, whatever the checkout's attributes
        // or the user's git configuration name: the diff is read to be reviewed, and
        // nothing may run to make it
        let diff = self.git_output(
            Some(&dir),
            &[
                "diff",
                "--no-ext-diff",
                "--no-textconv",
                "HEAD",
                "FETCH_HEAD",
            ],
        )?;
        let new_pkgbuild = self.git_output(Some(&dir), &["show", "FETCH_HEAD:PKGBUILD"])?;
        Ok(AurSyncOutcome::Changed { diff, new_pkgbuild })
    }

    /// Fetches Arch's packaging repository of `base` at the tag of `version`
    /// (what the repository's binary was built from) into its own checkout and
    /// returns the key the other functions know it by (`arch-<base>`). The
    /// address can be replaced for tests with `EMRAC_ARCH_PACKAGING_URL` (`{base}`
    /// stands for the name). Only the one tag is fetched.
    pub fn sync_arch(&self, base: &str, version: &str) -> Result<String> {
        if !crate::install_mode::valid_base(base) {
            return Err(Error::Help(format!(
                "'{base}' is not a package base name that can be fetched"
            )));
        }
        let key = format!("arch-{base}");
        let dir = self.build_dir(&key)?;
        let template = env::var("EMRAC_ARCH_PACKAGING_URL").unwrap_or_else(|_| {
            "https://gitlab.archlinux.org/archlinux/packaging/packages/{base}.git".to_string()
        });
        let url = template.replace("{base}", base);
        if !(url.starts_with("https://") || url.starts_with("file://")) {
            return Err(Error::Help(format!(
                "{url} is not an https:// address; the packaging source is only fetched over https"
            )));
        }
        if let Some(parent) = dir.parent() {
            fs::create_dir_all(parent).map_err(|source| Error::Io {
                context: format!("couldn't create '{}'", parent.display()),
                source,
            })?;
        }
        let mut last = None;
        for tag in crate::install_mode::tag_candidates(version) {
            // a clean checkout of exactly that tag, every time: nothing local survives
            let _ = fs::remove_dir_all(&dir);
            match self.git(
                None,
                &[
                    "clone",
                    "--depth",
                    "1",
                    "--branch",
                    &tag,
                    &url,
                    &dir.to_string_lossy(),
                ],
            ) {
                Ok(()) => return Ok(key),
                Err(e) => last = Some(e),
            }
        }
        let _ = fs::remove_dir_all(&dir);
        Err(match last {
            Some(Error::CommandFailed { stderr, .. }) => Error::Help(
                crate::install_mode::explain_fetch_failure(&stderr, base, version, &url),
            ),
            Some(other) => other,
            None => Error::Help("no tag to fetch".into()),
        })
    }

    /// The revision a checkout is at (the packaging source a build came from).
    pub fn head(&self, pkg: &str) -> Option<String> {
        let dir = self.build_dir(pkg).ok()?;
        self.git_output(Some(&dir), &["rev-parse", "HEAD"]).ok()
    }

    /// Fast-forwards the local checkout to what `sync` last fetched. Only
    /// call this after the caller has confirmed the `Changed` diff.
    pub fn advance(&self, pkg: &str) -> Result<()> {
        let dir = self.build_dir(pkg)?;
        self.git(Some(&dir), &["reset", "--hard", "FETCH_HEAD"])
    }

    /// Reads the PKGBUILD off the current checkout (used for the
    /// first-clone case, where it's already the version to review).
    pub fn read_pkgbuild(&self, pkg: &str) -> Result<String> {
        let path = self.build_dir(pkg)?.join("PKGBUILD");
        fs::read_to_string(&path).map_err(|source| Error::Io {
            context: format!("couldn't read the PKGBUILD at '{}'", path.display()),
            source,
        })
    }

    /// A file of the package's repo, from the working tree or (`rev`) from
    /// a git revision such as `FETCH_HEAD`. `None` if it isn't there.
    pub fn read_file(&self, pkg: &str, rev: Option<&str>, name: &str) -> Option<String> {
        let dir = self.build_dir(pkg).ok()?;
        match rev {
            None => fs::read_to_string(dir.join(name)).ok(),
            Some(rev) => self
                .git_output(Some(&dir), &["show", &format!("{rev}:{name}")])
                .ok(),
        }
    }

    /// Every file of the package's repo at `rev` (`HEAD` when `None`).
    pub fn list_files(&self, pkg: &str, rev: Option<&str>) -> Vec<String> {
        let Ok(dir) = self.build_dir(pkg) else {
            return Vec::new();
        };
        self.git_output(
            Some(&dir),
            &["ls-tree", "-r", "--name-only", rev.unwrap_or("HEAD")],
        )
        .map(|out| out.lines().map(str::to_string).collect())
        .unwrap_or_default()
    }

    /// A file's raw bytes at `rev` (`HEAD` when `None`).
    pub fn read_bytes(&self, pkg: &str, rev: Option<&str>, name: &str) -> Option<Vec<u8>> {
        let dir = self.build_dir(pkg).ok()?;
        let output = Command::new("git")
            .args(["show", &format!("{}:{name}", rev.unwrap_or("HEAD"))])
            .current_dir(&dir)
            .stdin(Stdio::null())
            .output()
            .ok()?;
        output.status.success().then_some(output.stdout)
    }

    /// Builds `pkg` from its cached checkout. See `build_in`.
    pub fn build(&self, pkg: &str, opts: BuildOptions) -> Result<()> {
        self.build_in(&self.build_dir(pkg)?, opts)
    }

    /// Builds the PKGBUILD in `dir` **without installing the package** (emrac
    /// inspects it first). Stdio is inherited so build output and the sudo
    /// prompt reach the terminal. Never runs as root (makepkg refuses anyway).
    ///
    /// Unsandboxed this is `makepkg -s`. Sandboxed it is three steps:
    /// dependencies and verified sources on the host (the only part that needs
    /// `sudo` and the network), then extraction/`prepare()` and
    /// `build()`/`package()` inside bubblewrap with the network off unless
    /// `opts.allow_network`. makepkg's "already built" exit (13) is fine: the
    /// existing package file is used.
    pub fn build_in(&self, dir: &Path, opts: BuildOptions) -> Result<()> {
        if !opts.sandbox {
            let mut args: Vec<String> = vec!["-s".into(), "--needed".into()];
            if opts.force {
                args.push("--force".into());
            }
            if !opts.interactive {
                args.push("--noconfirm".into());
            }
            let status = self.run_makepkg(dir, &args)?;
            return match status.code() {
                Some(0) | Some(MAKEPKG_ALREADY_BUILT) => Ok(()),
                _ => Err(failed("build", &status, "")),
            };
        }

        sandbox::probe().map_err(Error::SandboxUnavailable)?;
        // What the files are as the build starts. Everything below that runs on
        // the host (`makepkg --packagelist`, the dependency and source step) sources
        // the PKGBUILD, which runs its top-level code, and none of it may leave
        // different files behind.
        let recipe_before = crate::recipe_digest::read(dir)?;
        let unchanged = |dir: &Path| -> Result<()> {
            let changes = crate::recipe_digest::changes(
                &recipe_before,
                &crate::recipe_digest::read(dir)?,
                false,
            );
            if changes.is_empty() {
                Ok(())
            } else {
                Err(Error::RecipeChanged {
                    package: dir
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                    files: changes.join(", "),
                })
            }
        };
        if !opts.force {
            let built = self.built_files_in(dir).is_ok();
            unchanged(dir)?;
            if built {
                return Ok(());
            }
        }

        // 1. Dependencies and verified sources, on the host.
        let mut args: Vec<String> = vec!["-s".into(), "--verifysource".into(), "--needed".into()];
        if opts.force {
            args.push("--force".into());
        }
        if !opts.interactive {
            args.push("--noconfirm".into());
        }
        let status = self.run_makepkg(dir, &args)?;
        if !status.success() {
            return Err(failed("dependencies and sources", &status, ""));
        }

        unchanged(dir)?;

        let build_started = std::time::Instant::now();

        // 2 and 3, sandboxed.
        let spec = self.sandbox_spec(dir, opts.allow_network, &opts.limits);
        // Memory and process limits need a cgroup scope from the user's systemd
        // manager; if there is none, say so and carry on with the timeout and
        // tmpfs caps, which need nothing.
        let wants_scope = opts.limits.memory_percent > 0 || opts.limits.max_tasks > 0;
        let use_scope = wants_scope && sandbox::scope_available(&opts.limits);
        if wants_scope && !use_scope {
            crate::say!(
                crate::voice::Voice::Warns,
                "memory and process limits aren't available here (no systemd user session with cgroup v2); the build runs with the time and size limits only."
            );
        }
        let steps: [(&str, &[&str]); 2] = [
            (
                "extract and prepare",
                // Signatures were checked on the host (`--verifysource`, with
                // the user's keyring); the sandbox's home is empty, so it
                // could only fail on every signed source. Checksums are
                // still checked here.
                &[
                    "--nobuild",
                    "--nodeps",
                    "--noconfirm",
                    "--cleanbuild",
                    "--skippgpcheck",
                ],
            ),
            (
                "build and package",
                &["--noextract", "--nodeps", "--noconfirm"],
            ),
        ];
        let force_arg: &[&str] = if opts.force { &["--force"] } else { &[] };
        for (phase, args) in steps {
            let mut command = vec!["makepkg".to_string()];
            command.extend(args.iter().map(|a| a.to_string()));
            // makepkg refuses to start while a package file for this version
            // exists, whatever the phase, unless it is told to overwrite.
            command.extend(force_arg.iter().map(|a| a.to_string()));
            let look = Look::new(&dir_name(dir), false);
            let mut screen = look.as_ref().map(Look::screen);
            if let (Some(sc), Some(expected)) = (screen.as_mut(), opts.expected_secs) {
                sc.set_expected(expected * 1000, build_started.elapsed().as_millis() as u64);
            }
            let mut logged = match (&look, screen.as_mut()) {
                (Some(l), Some(sc)) => Some(l.logged(sc)),
                _ => None,
            };
            let (outcome, output) = sandbox::run(
                &spec,
                &command,
                &opts.limits,
                use_scope,
                logged
                    .as_mut()
                    .map(|l| l as &mut dyn crate::pacman_ui::Screen),
            )
            .map_err(|err| Error::CommandSpawn("bwrap".to_string(), err))?;
            drop(logged);
            let failed_run = match &outcome {
                Outcome::TimedOut => true,
                Outcome::Exited(status, _) => {
                    !status.success()
                        && !(status.code() == Some(MAKEPKG_ALREADY_BUILT)
                            && phase == "build and package")
                }
            };
            if failed_run {
                if let (Some(l), Some(sc)) = (&look, &screen) {
                    l.report_failure(sc);
                }
            }
            match &outcome {
                Outcome::TimedOut => {
                    return Err(Error::BuildFailed {
                        phase: phase.to_string(),
                        status: format!("timed out after {} minutes", opts.limits.timeout_minutes),
                        hint: ". Raise `build.timeout_minutes` (0 removes the limit)".into(),
                    });
                }
                Outcome::Exited(status, _) if status.success() => {}
                Outcome::Exited(status, _)
                    if status.code() == Some(MAKEPKG_ALREADY_BUILT)
                        && phase == "build and package" => {}
                Outcome::Exited(status, events) => {
                    // The kernel's own counters say why, when a limit did it.
                    let hint = if events.oom_kills > 0 {
                        format!(
                            ". It hit its memory limit ({}% of RAM) and was killed; raise `build.memory_percent` (0 removes the limit)",
                            opts.limits.memory_percent
                        )
                    } else if events.fork_denials > 0 {
                        format!(
                            ". It hit its process limit ({} tasks); raise `build.max_tasks` (0 removes the limit)",
                            opts.limits.max_tasks
                        )
                    } else if !opts.allow_network && sandbox::looks_like_network_failure(&output) {
                        format!(
                            ". The build tried to use the network, which the sandbox blocks; if it needs to download dependencies, {}",
                            crate::error::NETWORK_HINT
                        )
                    } else {
                        String::new()
                    };
                    return Err(failed(phase, status, &hint));
                }
            }
        }
        Ok(())
    }

    /// `makepkg` in `dir`, on the host. On a terminal its output is drawn in
    /// emrac's style through a pseudo-terminal (its questions and the sudo
    /// prompt are untouched); otherwise it owns the terminal.
    fn run_makepkg(&self, dir: &Path, args: &[String]) -> Result<std::process::ExitStatus> {
        if let Some(look) = Look::new(&dir_name(dir), true) {
            let mut screen = look.screen();
            let shown = {
                let mut logged = look.logged(&mut screen);
                crate::pacman_run::run_screen("makepkg", args, Some(dir), &mut logged)
            };
            match shown {
                Ok(Some(shown)) => {
                    if !shown.status.success() {
                        look.report_failure(&screen);
                    }
                    return Ok(shown.status);
                }
                Ok(None) => {}
                Err(err) => return Err(Error::CommandSpawn("makepkg".to_string(), err)),
            }
        }
        Command::new("makepkg")
            .args(args)
            .current_dir(dir)
            .status()
            .map_err(|err| Error::CommandSpawn("makepkg".to_string(), err))
    }

    fn sandbox_spec(&self, dir: &Path, network: bool, limits: &Limits) -> SandboxSpec {
        let host_env: Vec<(String, String)> = env::vars().collect();
        let home = env::var("HOME").map(PathBuf::from).unwrap_or_default();
        let mut extra_rw: Vec<PathBuf> = sandbox::makepkg_dirs();
        extra_rw.retain(|d| d != dir);
        SandboxSpec {
            dir: dir.to_path_buf(),
            extra_rw,
            home,
            network,
            tmpfs_bytes: limits.tmpfs_bytes(),
            hide_run_user: Path::new("/run/user").is_dir(),
            env: sandbox::clean_env(&host_env),
        }
    }

    /// The package files `build` produced (a split package makes several),
    /// per `makepkg --packagelist` — so a custom `PKGDEST` is honoured —
    /// keeping those that exist (the list also names an unbuilt `-debug`
    /// package).
    pub fn built_files(&self, pkg: &str) -> Result<Vec<PathBuf>> {
        self.built_files_in(&self.build_dir(pkg)?)
    }

    /// `built_files` for a PKGBUILD directory.
    pub fn built_files_in(&self, dir: &Path) -> Result<Vec<PathBuf>> {
        let output = Command::new("makepkg")
            .arg("--packagelist")
            .current_dir(dir)
            .stdin(Stdio::null())
            .output()
            .map_err(|err| Error::CommandSpawn("makepkg".to_string(), err))?;
        if !output.status.success() {
            return Err(Error::CommandFailed {
                command: format!("makepkg --packagelist (in {})", dir.display()),
                stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
            });
        }
        let files: Vec<PathBuf> = String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(|l| PathBuf::from(l.trim()))
            .filter(|p| !l_is_empty(p) && p.is_file())
            .collect();
        if files.is_empty() {
            return Err(Error::NoBuiltPackage(dir.display().to_string()));
        }
        Ok(files)
    }

    /// Whether emrac already has a git checkout of `pkg`'s AUR repo.
    pub fn has_checkout(&self, pkg: &str) -> bool {
        self.build_dir(pkg)
            .map(|dir| dir.join(".git").exists())
            .unwrap_or(false)
    }

    pub fn build_dir(&self, pkg: &str) -> Result<PathBuf> {
        let home = env::var("HOME").map_err(|_| Error::NoHomeDir)?;
        Ok(PathBuf::from(home).join(".cache/emrac/build").join(pkg))
    }

    fn git(&self, dir: Option<&Path>, args: &[&str]) -> Result<()> {
        self.git_output(dir, args).map(|_| ())
    }

    fn git_output(&self, dir: Option<&Path>, args: &[&str]) -> Result<String> {
        let mut cmd = Command::new("git");
        if let Some(dir) = dir {
            cmd.current_dir(dir);
        }
        cmd.args(args).stdin(Stdio::null());

        let output = cmd
            .output()
            .map_err(|err| Error::CommandSpawn("git".to_string(), err))?;

        if !output.status.success() {
            return Err(Error::CommandFailed {
                command: format!("git {}", args.join(" ")),
                stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
            });
        }

        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    }
}

impl Default for AurBuildBackend {
    fn default() -> Self {
        Self::new()
    }
}

/// Points a split package's directory at its base's checkout, which sits
/// beside it in the build cache.
/// The package a build directory is for (its last component).
fn dir_name(dir: &Path) -> String {
    dir.file_name().map_or_else(
        || "package".to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

fn link_to_base(dir: &Path, base: &str) -> Result<()> {
    std::os::unix::fs::symlink(base, dir).map_err(|source| Error::Io {
        context: format!("couldn't link '{}' to '{base}'", dir.display()),
        source,
    })
}

#[cfg(test)]
mod split_tests {
    use super::*;

    #[test]
    fn split_package_dir_resolves_to_the_base_checkout() {
        let root = env::temp_dir().join(format!("emrac-split-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("base")).unwrap();
        fs::write(root.join("base/PKGBUILD"), "pkgbase=base\n").unwrap();

        link_to_base(&root.join("base-jre"), "base").unwrap();

        assert_eq!(
            fs::read_to_string(root.join("base-jre/PKGBUILD")).unwrap(),
            "pkgbase=base\n"
        );
        fs::remove_dir_all(&root).unwrap();
    }
}
