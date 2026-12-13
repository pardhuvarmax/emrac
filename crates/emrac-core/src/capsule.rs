//! `emrac capsule` (u38): an environment, as a recipe of exact package versions, that can be
//! rebuilt as a private root without root and entered with no network. See
//! `docs/plan/r3/u38-environment-capsule.md`.

use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{Error, Result};

pub const FORMAT: u32 = 1;
/// Present in a root when it was built completely.
pub const ROOT_MARKER: &str = ".emrac-capsule-complete";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapsulePackage {
    pub name: String,
    /// `pkgver-pkgrel`, with an epoch (`1:2.3-1`) where there is one.
    pub version: String,
    pub repo: String,
    /// SHA-256 of the package file, when it was known without fetching.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Recipe {
    pub format: u32,
    pub arch: String,
    /// `YYYY-MM-DD`.
    pub created: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(rename = "package")]
    pub packages: Vec<CapsulePackage>,
}

fn plain(s: &str, extra: &str) -> bool {
    !s.is_empty()
        && s.len() <= 255
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || extra.contains(c))
}

impl Recipe {
    /// A recipe of `packages`, in name order.
    pub fn new(arch: &str, created: &str, mut packages: Vec<CapsulePackage>) -> Recipe {
        packages.sort_by(|a, b| a.name.cmp(&b.name));
        Recipe {
            format: FORMAT,
            arch: arch.to_string(),
            created: created.to_string(),
            note: None,
            packages,
        }
    }

    /// 12 hex digits that depend on the packages only (name, version and checksum), not on the
    /// order, the date or the note: the same environment has the same id wherever it is written.
    pub fn id(&self) -> String {
        let mut lines: Vec<String> = self
            .packages
            .iter()
            .map(|p| {
                format!(
                    "{} {} {}",
                    p.name,
                    p.version,
                    p.sha256.as_deref().unwrap_or("-")
                )
            })
            .collect();
        lines.sort();
        let digest = Sha256::digest(lines.join("\n").as_bytes());
        digest.iter().take(6).map(|b| format!("{b:02x}")).collect()
    }

    /// Whether the recipe is one this emrac may build: a recipe comes from someone else.
    pub fn validate(&self, host_arch: &str) -> Result<()> {
        let bad = |why: String| Err(Error::Capsule(why));
        if self.format != FORMAT {
            return bad(format!(
                "the recipe has format {}; this emrac reads format {FORMAT}",
                self.format
            ));
        }
        if self.arch != host_arch {
            return bad(format!(
                "the recipe is for {}, this machine is {host_arch}",
                self.arch
            ));
        }
        if self.packages.is_empty() {
            return bad("the recipe lists no packages".into());
        }
        let mut seen = HashSet::new();
        for p in &self.packages {
            if !plain(&p.name, "@._+-") || p.name.starts_with(['-', '.']) {
                return bad(format!("'{}' is not a package name", p.name));
            }
            if !plain(&p.version, "._+~:-") {
                return bad(format!("'{}' is not a version ({})", p.version, p.name));
            }
            if !plain(&p.repo, "._-") {
                return bad(format!(
                    "'{}' is not a repository name ({})",
                    p.repo, p.name
                ));
            }
            if let Some(h) = &p.sha256 {
                if h.len() != 64 || !h.chars().all(|c| c.is_ascii_hexdigit()) {
                    return bad(format!("the checksum of {} is not a SHA-256", p.name));
                }
            }
            if !seen.insert(p.name.as_str()) {
                return bad(format!("{} is listed twice", p.name));
            }
        }
        Ok(())
    }

    pub fn to_toml(&self) -> Result<String> {
        let body = toml::to_string(self).map_err(|e| Error::Capsule(e.to_string()))?;
        Ok(format!(
            "# An emrac capsule: the exact packages of an environment. Rebuild it with `emrac capsule enter`.\n{body}"
        ))
    }

    pub fn from_toml(text: &str) -> Result<Recipe> {
        toml::from_str(text).map_err(|e| Error::Capsule(format!("not a capsule recipe: {e}")))
    }

    pub fn read(path: &Path) -> Result<Recipe> {
        let text = fs::read_to_string(path)
            .map_err(|e| Error::Capsule(format!("{}: {e}", path.display())))?;
        Recipe::from_toml(&text)
    }

    pub fn write(&self, path: &Path) -> Result<()> {
        fs::write(path, self.to_toml()?)
            .map_err(|e| Error::Capsule(format!("{}: {e}", path.display())))
    }
}

/// An installed package as the walk over dependencies sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub name: String,
    pub version: String,
    /// What it needs, as dependency expressions (`glibc>=2.40`, `libfoo.so=1-64`).
    pub deps: Vec<String>,
}

/// `roots` and, transitively, every package that satisfies what they need, each once, in name
/// order; and the wants nothing satisfied. `lookup` answers for a name or a dependency
/// expression with the installed package that satisfies it.
pub fn closure(
    roots: &[String],
    lookup: &dyn Fn(&str) -> Option<Node>,
) -> (Vec<(String, String)>, Vec<String>) {
    let mut seen: HashMap<String, String> = HashMap::new();
    let mut missing = Vec::new();
    let mut queue: VecDeque<String> = roots.iter().cloned().collect();
    while let Some(want) = queue.pop_front() {
        match lookup(&want) {
            None => {
                if !missing.contains(&want) {
                    missing.push(want);
                }
            }
            Some(node) => {
                if seen.contains_key(&node.name) {
                    continue;
                }
                seen.insert(node.name.clone(), node.version.clone());
                queue.extend(node.deps);
            }
        }
    }
    let mut out: Vec<(String, String)> = seen.into_iter().collect();
    out.sort();
    (out, missing)
}

/// The `pacman.conf` for building the private root: every file was checked before, so pacman
/// does not check again (it has no keyring here), and no repository is needed for `-U`.
pub fn pacman_conf() -> &'static str {
    "[options]\nSigLevel = Never\nLocalFileSigLevel = Never\nArchitecture = auto\n"
}

/// `bwrap` arguments (without `bwrap`) that run `pacman -U files...` into `root` as the root of a
/// user namespace, so that no privilege is needed and the host's pacman database is not touched.
pub fn build_args(root: &Path, conf: &Path, hookdir: &Path, files: &[PathBuf]) -> Vec<String> {
    let mut a: Vec<String> = [
        "--unshare-user",
        "--uid",
        "0",
        "--gid",
        "0",
        "--dev-bind",
        "/",
        "/",
        "pacman",
        "--config",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    a.push(conf.display().to_string());
    a.extend(["-r".to_string(), root.display().to_string()]);
    a.extend([
        "--dbpath".to_string(),
        root.join("var/lib/pacman").display().to_string(),
    ]);
    a.extend(["--noscriptlet", "--noconfirm"].map(String::from));
    a.extend(["--hookdir".to_string(), hookdir.display().to_string()]);
    a.push("-U".to_string());
    a.extend(files.iter().map(|f| f.display().to_string()));
    a
}

/// `bwrap` arguments (without `bwrap`) that run `command` in the built `root`: no network unless
/// `net`, no home directory, a temporary `/tmp`, the current directory at `/work` (read-only
/// unless `rw`), the root itself read-only.
pub fn enter_args(root: &Path, cwd: &Path, net: bool, rw: bool, command: &[String]) -> Vec<String> {
    let mut a: Vec<String> = [
        "--unshare-user",
        "--uid",
        "0",
        "--gid",
        "0",
        "--unshare-pid",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    if !net {
        a.push("--unshare-net".to_string());
    }
    a.extend([
        "--ro-bind".to_string(),
        root.display().to_string(),
        "/".to_string(),
    ]);
    a.extend(
        [
            "--dev", "/dev", "--proc", "/proc", "--tmpfs", "/tmp", "--tmpfs", "/run",
        ]
        .map(String::from),
    );
    a.extend([
        if rw { "--bind" } else { "--ro-bind" }.to_string(),
        cwd.display().to_string(),
        "/work".to_string(),
    ]);
    if net {
        a.extend(["--ro-bind", "/etc/resolv.conf", "/etc/resolv.conf"].map(String::from));
    }
    a.extend(["--setenv", "HOME", "/tmp", "--chdir", "/work", "--"].map(String::from));
    a.extend(command.iter().cloned());
    a
}

/// The shell to open when no command is given: `bash`, else `sh`, if the root has one.
pub fn default_shell(root: &Path) -> Option<String> {
    ["usr/bin/bash", "usr/bin/sh"]
        .iter()
        .find(|p| root.join(p).exists())
        .map(|p| format!("/{p}"))
}

/// Where the root of recipe `id` is built: `~/.cache/emrac/capsules/<id>/root`.
pub fn root_dir(id: &str) -> Result<PathBuf> {
    let home = std::env::var("HOME").map_err(|_| Error::NoHomeDir)?;
    Ok(PathBuf::from(home)
        .join(".cache/emrac/capsules")
        .join(id)
        .join("root"))
}

/// Whether the root was built completely.
pub fn is_built(root: &Path) -> bool {
    root.join(ROOT_MARKER).is_file()
}

/// SHA-256 of a file, as hex.
pub fn file_sha256(path: &Path) -> Result<String> {
    use std::io::Read;
    let mut f =
        fs::File::open(path).map_err(|e| Error::Capsule(format!("{}: {e}", path.display())))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = f
            .read(&mut buf)
            .map_err(|e| Error::Capsule(format!("{}: {e}", path.display())))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pkg(name: &str, version: &str) -> CapsulePackage {
        CapsulePackage {
            name: name.into(),
            version: version.into(),
            repo: "extra".into(),
            sha256: None,
        }
    }

    fn recipe() -> Recipe {
        Recipe::new(
            "x86_64",
            "2026-12-13",
            vec![pkg("jq", "1.8.2-1"), pkg("glibc", "2.44-1")],
        )
    }

    #[test]
    fn a_recipe_survives_a_round_trip_in_name_order() {
        let r = recipe();
        assert_eq!(r.packages[0].name, "glibc", "sorted by name");
        let again = Recipe::from_toml(&r.to_toml().unwrap()).unwrap();
        assert_eq!(again, r);
        assert!(r.to_toml().unwrap().contains("[[package]]"));
    }

    #[test]
    fn the_id_follows_the_packages_and_nothing_else() {
        let a = recipe();
        let mut b = Recipe::new(
            "x86_64",
            "2030-01-01",
            vec![pkg("glibc", "2.44-1"), pkg("jq", "1.8.2-1")],
        );
        b.note = Some("another day, another note".into());
        assert_eq!(a.id(), b.id(), "date, note and order do not matter");
        assert_eq!(a.id().len(), 12);
        let mut c = recipe();
        c.packages[0].version = "2.45-1".into();
        assert_ne!(a.id(), c.id(), "a version changes it");
        let mut d = recipe();
        d.packages[0].sha256 = Some("a".repeat(64));
        assert_ne!(a.id(), d.id(), "a checksum changes it");
    }

    #[test]
    fn a_good_recipe_validates_and_a_foreign_one_is_refused_with_its_reason() {
        assert!(recipe().validate("x86_64").is_ok());
        let why = |r: &Recipe| r.validate("x86_64").unwrap_err().to_string();
        let mut r = recipe();
        r.format = 2;
        assert!(why(&r).contains("format 2"), "{}", why(&r));
        let mut r = recipe();
        r.arch = "aarch64".into();
        assert!(why(&r).contains("aarch64"), "{}", why(&r));
        let mut r = recipe();
        r.packages.clear();
        assert!(why(&r).contains("no packages"));
        for bad in ["../evil", "a b", "-rf", ".hidden", "x;y", "a/b", ""] {
            let mut r = recipe();
            r.packages[0].name = bad.into();
            assert!(why(&r).contains("not a package name"), "{bad}: {}", why(&r));
        }
        for bad in ["1.0/../x", "1 0", "1;2", ""] {
            let mut r = recipe();
            r.packages[0].version = bad.into();
            assert!(why(&r).contains("not a version"), "{bad}: {}", why(&r));
        }
        let mut r = recipe();
        r.packages[0].sha256 = Some("zz".into());
        assert!(why(&r).contains("SHA-256"));
        let mut r = recipe();
        r.packages.push(pkg("jq", "1.8.2-1"));
        assert!(why(&r).contains("twice"), "{}", why(&r));
        // epochs, tildes and plus signs in versions are real
        let mut r = recipe();
        r.packages[0].version = "1:2.3~rc1+git-4".into();
        assert!(r.validate("x86_64").is_ok());
    }

    #[test]
    fn a_text_that_is_not_a_recipe_is_an_error() {
        assert!(Recipe::from_toml("this is not = [toml").is_err());
        assert!(
            Recipe::from_toml("format = 1\n").is_err(),
            "no packages table"
        );
    }

    fn graph() -> impl Fn(&str) -> Option<Node> {
        move |want| {
            let name = want.split(['>', '<', '=']).next().unwrap();
            let (version, deps): (&str, &[&str]) = match name {
                "jq" => ("1.8", &["oniguruma", "glibc>=2.40"]),
                "oniguruma" => ("6.9", &["glibc"]),
                "glibc" => ("2.44", &["filesystem", "tzdata"]),
                "filesystem" => ("2024", &[]),
                "tzdata" => ("2025", &["glibc"]), // a cycle
                _ => return None,
            };
            Some(Node {
                name: name.into(),
                version: version.into(),
                deps: deps.iter().map(|s| s.to_string()).collect(),
            })
        }
    }

    #[test]
    fn the_closure_walks_each_package_once_in_name_order_even_around_a_cycle() {
        let (all, missing) = closure(&["jq".into()], &graph());
        let names: Vec<&str> = all.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["filesystem", "glibc", "jq", "oniguruma", "tzdata"]);
        assert!(missing.is_empty());
        assert_eq!(all[1], ("glibc".to_string(), "2.44".to_string()));
    }

    #[test]
    fn a_want_nothing_satisfies_is_reported_once_and_does_not_stop_the_walk() {
        let (all, missing) = closure(
            &["jq".into(), "ghost-pkg".into(), "ghost-pkg".into()],
            &graph(),
        );
        assert_eq!(missing, ["ghost-pkg"]);
        assert!(all.iter().any(|(n, _)| n == "jq"));
    }

    #[test]
    fn the_build_runs_pacman_into_the_private_root_with_nothing_that_runs_code() {
        let args = build_args(
            Path::new("/c/root"),
            Path::new("/c/pacman.conf"),
            Path::new("/c/hooks"),
            &[
                PathBuf::from("/p/a.pkg.tar.zst"),
                PathBuf::from("/p/b.pkg.tar.zst"),
            ],
        );
        assert_eq!(&args[..5], ["--unshare-user", "--uid", "0", "--gid", "0"]);
        let at = |flag: &str| args.iter().position(|a| a == flag).unwrap();
        assert_eq!(args[at("-r") + 1], "/c/root");
        assert_eq!(args[at("--dbpath") + 1], "/c/root/var/lib/pacman");
        assert_eq!(args[at("--hookdir") + 1], "/c/hooks");
        assert!(args.contains(&"--noscriptlet".to_string()));
        assert_eq!(
            args[at("-U") + 1..],
            ["/p/a.pkg.tar.zst", "/p/b.pkg.tar.zst"]
        );
    }

    #[test]
    fn the_shell_has_no_network_no_home_and_a_read_only_view_of_the_current_directory() {
        let cmd = vec!["/usr/bin/sh".to_string()];
        let a = enter_args(Path::new("/r"), Path::new("/proj"), false, false, &cmd);
        assert!(a.contains(&"--unshare-net".to_string()));
        let at = |args: &[String], f: &str| args.iter().position(|x| x == f).unwrap();
        assert_eq!(
            a[at(&a, "--ro-bind") + 1..at(&a, "--ro-bind") + 3],
            ["/r", "/"]
        );
        assert!(
            a.windows(3).any(|w| w == ["--ro-bind", "/proj", "/work"]),
            "{a:?}"
        );
        assert!(!a.iter().any(|x| x.contains("/home")), "no home directory");
        assert_eq!(a.last().unwrap(), "/usr/bin/sh");
        assert!(a.iter().position(|x| x == "--").unwrap() < a.len() - 1);
        // --net and --rw change exactly that
        let b = enter_args(Path::new("/r"), Path::new("/proj"), true, true, &cmd);
        assert!(!b.contains(&"--unshare-net".to_string()));
        assert!(b.windows(3).any(|w| w == ["--bind", "/proj", "/work"]));
        assert!(b
            .windows(3)
            .any(|w| w == ["--ro-bind", "/etc/resolv.conf", "/etc/resolv.conf"]));
    }

    #[test]
    fn the_shell_is_the_roots_own_bash_else_sh_else_none() {
        let d = std::env::temp_dir().join(format!("emrac-capsule-shell-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("usr/bin")).unwrap();
        assert_eq!(default_shell(&d), None);
        fs::write(d.join("usr/bin/sh"), "x").unwrap();
        assert_eq!(default_shell(&d).as_deref(), Some("/usr/bin/sh"));
        fs::write(d.join("usr/bin/bash"), "x").unwrap();
        assert_eq!(default_shell(&d).as_deref(), Some("/usr/bin/bash"));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_root_is_built_only_when_its_marker_is_there_and_a_checksum_is_the_files() {
        let d = std::env::temp_dir().join(format!("emrac-capsule-marker-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        assert!(!is_built(&d));
        fs::write(d.join(ROOT_MARKER), "").unwrap();
        assert!(is_built(&d));
        fs::write(d.join("f"), "abc").unwrap();
        assert_eq!(
            file_sha256(&d.join("f")).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let _ = fs::remove_dir_all(&d);
    }
}
