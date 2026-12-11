//! What `pacman-conf` says, kept (u33).
//!
//! Every command that opens libalpm asked `pacman-conf` three or four times
//! (`RootDir`, `DBPath`, `--repo-list`, `HookDir`), each a process of its own: about
//! 2.5 ms apiece, a third of the time of `emrac orphans`. The answers only change
//! when the configuration does, so they are kept with a fingerprint of
//! `/etc/pacman.conf` and the files it includes, and `pacman-conf` is run again
//! only when that is not the same. A cache that cannot be read or written costs
//! nothing but the process it was to save.

use std::collections::BTreeMap;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Default, Serialize, Deserialize)]
struct Stored {
    fingerprint: String,
    answers: BTreeMap<String, Vec<String>>,
}

fn stamp(path: &Path) -> String {
    match std::fs::metadata(path) {
        Ok(m) => format!(
            "{}:{}.{}:{}",
            path.display(),
            m.mtime(),
            m.mtime_nsec(),
            m.len()
        ),
        Err(_) => format!("{}:missing", path.display()),
    }
}

/// The files an `Include =` line names: a plain path, or one with a `*` in its
/// last part (`/etc/pacman.d/*.conf`), in the order of the directory's names.
fn included(spec: &str) -> Vec<PathBuf> {
    let path = Path::new(spec.trim());
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return Vec::new();
    };
    if !name.contains('*') {
        return vec![path.to_path_buf()];
    }
    let dir = path.parent().unwrap_or(Path::new("/"));
    let (head, tail) = name.split_once('*').unwrap_or((name, ""));
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            n.starts_with(head) && n.ends_with(tail) && n.len() >= head.len() + tail.len()
        })
        .map(|e| e.path())
        .collect();
    found.sort();
    found
}

/// A stamp of the file and of every file it includes (to three levels), and of the
/// directory a `*` was looked for in.
pub fn fingerprint_of(main: &Path) -> String {
    fn walk(file: &Path, depth: usize, out: &mut Vec<String>) {
        out.push(stamp(file));
        if depth == 0 {
            return;
        }
        let Ok(text) = std::fs::read_to_string(file) else {
            return;
        };
        for line in text.lines() {
            let line = line.trim();
            if let Some(rest) = line.strip_prefix("Include") {
                let Some(spec) = rest.trim_start().strip_prefix('=') else {
                    continue;
                };
                if spec.contains('*') {
                    if let Some(dir) = Path::new(spec.trim()).parent() {
                        out.push(stamp(dir));
                    }
                }
                for inc in included(spec) {
                    walk(&inc, depth - 1, out);
                }
            }
        }
    }
    let mut parts = vec![format!("v1 {}", env!("CARGO_PKG_VERSION"))];
    walk(main, 3, &mut parts);
    parts.join("|")
}

fn cache_file() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("HOME")?).join(".cache/emrac/pacman-conf.json"))
}

fn read_stored(file: &Path) -> Option<Stored> {
    serde_json::from_str(&std::fs::read_to_string(file).ok()?).ok()
}

fn get_at(file: &Path, fingerprint: &str, key: &str) -> Option<Vec<String>> {
    let stored = read_stored(file)?;
    (stored.fingerprint == fingerprint)
        .then(|| stored.answers.get(key).cloned())
        .flatten()
}

fn put_at(file: &Path, fingerprint: &str, key: &str, value: &[String]) {
    // answers kept for another configuration are not kept
    let mut stored = read_stored(file)
        .filter(|s| s.fingerprint == fingerprint)
        .unwrap_or_else(|| Stored {
            fingerprint: fingerprint.to_string(),
            answers: BTreeMap::new(),
        });
    stored.answers.insert(key.to_string(), value.to_vec());
    let Ok(text) = serde_json::to_string(&stored) else {
        return;
    };
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let tmp = file.with_extension("json.part");
    if std::fs::write(&tmp, text).is_ok() {
        let _ = std::fs::rename(&tmp, file);
    }
}

const MAIN: &str = "/etc/pacman.conf";

/// The kept answer for `pacman-conf <key>`, if the configuration is as it was.
pub fn get(key: &str) -> Option<Vec<String>> {
    get_at(&cache_file()?, &fingerprint_of(Path::new(MAIN)), key)
}

/// Keeps the answer for `pacman-conf <key>`.
pub fn put(key: &str, value: &[String]) {
    if let Some(file) = cache_file() {
        put_at(&file, &fingerprint_of(Path::new(MAIN)), key, value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("emrac-cc-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("conf.d")).unwrap();
        std::fs::write(
            dir.join("pacman.conf"),
            format!(
                "[options]\nDBPath = /x\n[core]\nInclude = {0}/mirrorlist\n[extra]\nInclude = {0}/conf.d/*.conf\n",
                dir.display()
            ),
        )
        .unwrap();
        std::fs::write(dir.join("mirrorlist"), "Server = a\n").unwrap();
        std::fs::write(dir.join("conf.d/one.conf"), "Server = b\n").unwrap();
        dir
    }

    #[test]
    fn answers_are_kept_while_the_configuration_is_the_same() {
        let dir = scratch("same");
        let cache = dir.join("cache.json");
        let fp = fingerprint_of(&dir.join("pacman.conf"));
        assert_eq!(get_at(&cache, &fp, "DBPath"), None);
        put_at(&cache, &fp, "DBPath", &["/x".to_string()]);
        put_at(
            &cache,
            &fp,
            "--repo-list",
            &["core".to_string(), "extra".to_string()],
        );
        assert_eq!(get_at(&cache, &fp, "DBPath"), Some(vec!["/x".to_string()]));
        assert_eq!(get_at(&cache, &fp, "--repo-list").unwrap().len(), 2);
        assert_eq!(
            get_at(&cache, &fp, "HookDir"),
            None,
            "only what was asked is kept"
        );
        assert_eq!(fingerprint_of(&dir.join("pacman.conf")), fp);
    }

    #[test]
    fn a_change_to_the_file_an_include_or_a_new_file_in_a_glob_makes_them_stale() {
        let dir = scratch("stale");
        let conf = dir.join("pacman.conf");
        let cache = dir.join("cache.json");
        let before = fingerprint_of(&conf);
        put_at(&cache, &before, "DBPath", &["/x".to_string()]);

        // the main file edited (another size)
        std::fs::write(&conf, std::fs::read_to_string(&conf).unwrap() + "# more\n").unwrap();
        let edited = fingerprint_of(&conf);
        assert_ne!(edited, before);
        assert_eq!(get_at(&cache, &edited, "DBPath"), None);

        // an included file edited
        let kept = fingerprint_of(&conf);
        std::fs::write(dir.join("mirrorlist"), "Server = a\nServer = c\n").unwrap();
        assert_ne!(fingerprint_of(&conf), kept);

        // a file that appears where a `*` looks
        let kept = fingerprint_of(&conf);
        std::fs::write(dir.join("conf.d/two.conf"), "Server = d\n").unwrap();
        assert_ne!(fingerprint_of(&conf), kept);
    }

    #[test]
    fn answers_kept_for_another_configuration_are_dropped_when_new_ones_are_kept() {
        let dir = scratch("drop");
        let cache = dir.join("cache.json");
        put_at(&cache, "old", "DBPath", &["/old".to_string()]);
        put_at(&cache, "new", "RootDir", &["/".to_string()]);
        assert_eq!(get_at(&cache, "new", "DBPath"), None);
        assert_eq!(
            get_at(&cache, "new", "RootDir"),
            Some(vec!["/".to_string()])
        );
    }

    #[test]
    fn a_broken_or_missing_cache_is_no_answer() {
        let dir = scratch("broken");
        let cache = dir.join("cache.json");
        std::fs::write(&cache, "not json").unwrap();
        assert_eq!(get_at(&cache, "x", "DBPath"), None);
        assert_eq!(get_at(&dir.join("missing.json"), "x", "DBPath"), None);
    }

    #[test]
    fn a_missing_configuration_has_a_fingerprint_that_says_so() {
        let fp = fingerprint_of(Path::new("/nonexistent/pacman.conf"));
        assert!(fp.contains("missing"), "{fp}");
    }

    #[test]
    fn a_glob_finds_files_by_their_ends() {
        let dir = scratch("glob");
        let spec = format!("{}/conf.d/*.conf", dir.display());
        assert_eq!(included(&spec).len(), 1);
        std::fs::write(dir.join("conf.d/skip.txt"), "").unwrap();
        assert_eq!(included(&spec).len(), 1);
        assert_eq!(included(&format!("{}/mirrorlist", dir.display())).len(), 1);
    }
}
