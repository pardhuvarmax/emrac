//! `emrac confevolve` (u39): settings in the user's config files that an installed package's
//! version removed or renamed, from declarative tables. See `docs/plan/r3/u39-config-migration.md`.

use std::cmp::Ordering;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::{Error, Result};

pub const BUILTIN: &str = include_str!("confevolve_rules.toml");
/// Suffix of the copy made before a rewrite.
pub const BACKUP_SUFFIX: &str = ".emrac-before-confevolve";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Removed,
    Renamed,
    Judgement,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Rule {
    pub package: String,
    pub since: String,
    pub files: Vec<String>,
    pub key: String,
    pub kind: Kind,
    #[serde(default)]
    pub to: Option<String>,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub link: Option<String>,
}

#[derive(Deserialize)]
struct Table {
    #[serde(default)]
    rule: Vec<Rule>,
}

fn plain(s: &str, extra: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || extra.contains(c))
}

impl Rule {
    fn validate(&self) -> Result<()> {
        let bad = |why: String| {
            Err(Error::Confevolve(format!(
                "migration rule for {}: {why}",
                self.package
            )))
        };
        if !plain(&self.package, "@._+-") {
            return bad("the package name is not plain".into());
        }
        if !plain(&self.since, "._+~:-") {
            return bad(format!("'{}' is not a version", self.since));
        }
        if !plain(&self.key, "._-:/") {
            return bad(format!("'{}' is not a plain key", self.key));
        }
        if self.files.is_empty() {
            return bad("no files".into());
        }
        for f in &self.files {
            let ok = (f.starts_with('/') || f.starts_with("~/"))
                && !f.contains("..")
                && !f.contains('\0');
            if !ok {
                return bad(format!("'{f}' is not an absolute path or one under ~/"));
            }
        }
        match (self.kind, &self.to) {
            (Kind::Renamed, Some(to)) if plain(to, "._-:/") => {}
            (Kind::Renamed, _) => return bad("a rename needs a plain `to`".into()),
            (_, Some(_)) => return bad("only a rename has `to`".into()),
            _ => {}
        }
        Ok(())
    }
}

/// Rules from a table's text, every one validated.
pub fn parse(text: &str) -> Result<Vec<Rule>> {
    let table: Table =
        toml::from_str(text).map_err(|e| Error::Confevolve(format!("migration table: {e}")))?;
    for r in &table.rule {
        r.validate()?;
    }
    Ok(table.rule)
}

/// The shipped rules and the user's (`~/.config/emrac/migrations/*.toml`, in name order). A user
/// table that does not parse is an error that names it, not silently skipped.
pub fn load(home: &Path) -> Result<Vec<Rule>> {
    let mut rules = parse(BUILTIN)?;
    let dir = home.join(".config/emrac/migrations");
    if let Ok(rd) = fs::read_dir(&dir) {
        let mut files: Vec<PathBuf> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "toml"))
            .collect();
        files.sort();
        for f in files {
            let text = fs::read_to_string(&f)
                .map_err(|e| Error::Confevolve(format!("{}: {e}", f.display())))?;
            rules.extend(
                parse(&text).map_err(|e| Error::Confevolve(format!("{}: {e}", f.display())))?,
            );
        }
    }
    Ok(rules)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub rule: Rule,
    pub file: PathBuf,
    /// 1-based.
    pub line: usize,
    pub text: String,
}

fn expand(path: &str, home: &Path) -> PathBuf {
    match path.strip_prefix("~/") {
        Some(rest) => home.join(rest),
        None => PathBuf::from(path),
    }
}

/// Whether `line` is a setting of `key`: its first word is the key, followed by `=`, a space or
/// the end of the line; comment lines never match.
pub fn is_setting(line: &str, key: &str) -> bool {
    let t = line.trim_start();
    if t.starts_with('#') || t.starts_with(';') {
        return false;
    }
    match t.strip_prefix(key) {
        Some(rest) => rest.is_empty() || rest.starts_with(['=', ' ', '\t', '\r']),
        None => false,
    }
}

/// What the rules find. `installed` gives a package's installed version; `read` a file's text
/// (`None` when it is missing or unreadable).
pub fn scan(
    rules: &[Rule],
    home: &Path,
    installed: &dyn Fn(&str) -> Option<String>,
    read: &dyn Fn(&Path) -> Option<String>,
) -> Vec<Finding> {
    let mut out = Vec::new();
    for rule in rules {
        let Some(version) = installed(&rule.package) else {
            continue;
        };
        if crate::downgrade::vercmp(&version, &rule.since) == Ordering::Less {
            continue;
        }
        for f in &rule.files {
            let path = expand(f, home);
            let Some(text) = read(&path) else { continue };
            for (i, line) in text.lines().enumerate() {
                if is_setting(line, &rule.key) {
                    out.push(Finding {
                        rule: rule.clone(),
                        file: path.clone(),
                        line: i + 1,
                        text: line.to_string(),
                    });
                }
            }
        }
    }
    out
}

/// `text` with every setting of `from` renamed to `to`; only the key's characters change.
/// Returns the new text and how many lines changed.
pub fn rename_key(text: &str, from: &str, to: &str) -> (String, usize) {
    let mut out = String::with_capacity(text.len());
    let mut n = 0;
    for line in text.split_inclusive('\n') {
        if is_setting(line, from) {
            let start = line.len() - line.trim_start().len();
            out.push_str(&line[..start]);
            out.push_str(to);
            out.push_str(&line[start + from.len()..]);
            n += 1;
        } else {
            out.push_str(line);
        }
    }
    (out, n)
}

pub fn backup_path(file: &Path) -> PathBuf {
    let mut s = file.as_os_str().to_os_string();
    s.push(BACKUP_SUFFIX);
    PathBuf::from(s)
}

/// Writes `new` over `file` after copying it to `file.emrac-before-confevolve`; the mode is kept
/// and the new text is renamed into place, so a reader never sees half a file.
pub fn write_with_backup(file: &Path, new: &str) -> Result<()> {
    let err = |e: std::io::Error| Error::Confevolve(format!("{}: {e}", file.display()));
    let backup = backup_path(file);
    fs::copy(file, &backup).map_err(err)?;
    let mut tmp = file.as_os_str().to_os_string();
    tmp.push(".emrac-new");
    let tmp = PathBuf::from(tmp);
    let result = (|| {
        fs::write(&tmp, new)?;
        fs::set_permissions(&tmp, fs::metadata(file)?.permissions())?;
        fs::rename(&tmp, file)
    })();
    if let Err(e) = result {
        let _ = fs::remove_file(&tmp);
        return Err(err(e));
    }
    Ok(())
}

/// Puts the copy made before the last rewrite back.
pub fn revert(file: &Path) -> Result<()> {
    let backup = backup_path(file);
    if !backup.is_file() {
        return Err(Error::Confevolve(format!(
            "there is no copy of {} from before a rewrite ({})",
            file.display(),
            backup.display()
        )));
    }
    fs::copy(&backup, file).map_err(|e| Error::Confevolve(format!("{}: {e}", file.display())))?;
    fs::remove_file(&backup)
        .map_err(|e| Error::Confevolve(format!("{}: {e}", backup.display())))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(key: &str, kind: &str, extra: &str) -> String {
        format!(
            "[[rule]]\npackage = \"foo\"\nsince = \"2.0\"\nfiles = [\"~/.config/foo.conf\"]\nkey = \"{key}\"\nkind = \"{kind}\"\n{extra}"
        )
    }

    #[test]
    fn the_shipped_table_parses_and_every_rule_is_valid() {
        let rules = parse(BUILTIN).unwrap();
        assert!(rules.len() >= 2);
        assert!(rules.iter().all(|r| r.link.is_some() && !r.note.is_empty()));
    }

    #[test]
    fn a_rule_from_outside_is_refused_when_it_is_not_plain() {
        assert!(parse(&rule("old", "removed", "")).is_ok());
        assert!(parse(&rule("old", "renamed", "to = \"new\"\n")).is_ok());
        for bad in [
            rule("a b", "removed", ""),
            rule("a=b", "removed", ""),
            rule("", "removed", ""),
            rule("old", "renamed", ""),
            rule("old", "removed", "to = \"x\"\n"),
            rule("old", "renamed", "to = \"x y\"\n"),
            rule("old", "deleted", ""),
            rule("old", "removed", "").replace("~/.config/foo.conf", "../etc/x"),
            rule("old", "removed", "").replace("~/.config/foo.conf", "relative"),
            rule("old", "removed", "").replace("since = \"2.0\"", "since = \"2 0\""),
            rule("old", "removed", "").replace("files = [\"~/.config/foo.conf\"]", "files = []"),
        ] {
            assert!(parse(&bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_setting_is_the_first_word_and_comments_and_longer_keys_do_not_match() {
        assert!(is_setting("old = 1", "old"));
        assert!(is_setting("old=1", "old"));
        assert!(is_setting("   old", "old"));
        assert!(is_setting("\told\t= 1\r\n", "old"));
        assert!(!is_setting("# old = 1", "old"));
        assert!(!is_setting("  ; old = 1", "old"));
        assert!(!is_setting("older = 1", "old"));
        assert!(!is_setting("x = old", "old"));
        assert!(!is_setting("", "old"));
    }

    #[test]
    fn a_rename_changes_only_the_keys_characters() {
        let text = "# old = kept\n[s]\n  old = 1\nolder = 2\nold\r\nold=3   # why\n";
        let (new, n) = rename_key(text, "old", "new");
        assert_eq!(n, 3);
        assert_eq!(
            new,
            "# old = kept\n[s]\n  new = 1\nolder = 2\nnew\r\nnew=3   # why\n"
        );
        let (same, none) = rename_key("a = 1\n", "old", "new");
        assert_eq!((same.as_str(), none), ("a = 1\n", 0));
    }

    fn files_with(text: &'static str) -> impl Fn(&Path) -> Option<String> {
        move |p: &Path| p.ends_with(".config/foo.conf").then(|| text.to_string())
    }

    #[test]
    fn findings_name_the_file_and_line_and_follow_the_installed_version() {
        let rules = parse(&rule("old", "removed", "")).unwrap();
        let home = Path::new("/h");
        let read = files_with("a = 1\n# old\nold = 2\n");
        let at = |v: &'static str| move |_: &str| Some(v.to_string());
        let found = scan(&rules, home, &at("2.0"), &read);
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].line, found[0].text.as_str()), (3, "old = 2"));
        assert_eq!(found[0].file, Path::new("/h/.config/foo.conf"));
        assert_eq!(
            scan(&rules, home, &at("3.1-2"), &read).len(),
            1,
            "above since"
        );
        assert!(
            scan(&rules, home, &at("1.9"), &read).is_empty(),
            "below since: not yet removed"
        );
        assert!(
            scan(&rules, home, &|_: &str| None, &read).is_empty(),
            "package not installed"
        );
        assert!(
            scan(&rules, home, &at("2.0"), &|_: &Path| None).is_empty(),
            "file missing"
        );
    }

    fn scratch(name: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("emrac-confevolve-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_rewrite_keeps_a_copy_and_the_mode_and_revert_puts_it_back() {
        use std::os::unix::fs::PermissionsExt;
        let d = scratch("rewrite");
        let f = d.join("c.conf");
        fs::write(&f, "old = 1\n").unwrap();
        fs::set_permissions(&f, fs::Permissions::from_mode(0o640)).unwrap();
        write_with_backup(&f, "new = 1\n").unwrap();
        assert_eq!(fs::read_to_string(&f).unwrap(), "new = 1\n");
        assert_eq!(fs::read_to_string(backup_path(&f)).unwrap(), "old = 1\n");
        assert_eq!(
            fs::metadata(&f).unwrap().permissions().mode() & 0o777,
            0o640
        );
        assert!(!d.join("c.conf.emrac-new").exists());
        revert(&f).unwrap();
        assert_eq!(fs::read_to_string(&f).unwrap(), "old = 1\n");
        assert!(!backup_path(&f).exists());
        assert!(revert(&f).is_err(), "nothing left to revert");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn user_tables_are_read_in_name_order_and_a_broken_one_names_itself() {
        let d = scratch("load");
        let dir = d.join(".config/emrac/migrations");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("b.toml"), rule("two", "removed", "")).unwrap();
        fs::write(dir.join("a.toml"), rule("one", "removed", "")).unwrap();
        fs::write(dir.join("note.txt"), "not a table").unwrap();
        let builtin = parse(BUILTIN).unwrap().len();
        let rules = load(&d).unwrap();
        assert_eq!(rules.len(), builtin + 2);
        assert_eq!(rules[builtin].key, "one");
        fs::write(dir.join("c.toml"), "[[rule]]\nkey = 1").unwrap();
        let e = load(&d).unwrap_err().to_string();
        assert!(e.contains("c.toml"), "{e}");
        let _ = fs::remove_dir_all(&d);
    }
}
