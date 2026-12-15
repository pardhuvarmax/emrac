//! `emrac confevolve` (u39): settings in the user's config files that an installed package's
//! version removed or renamed, from declarative tables. See `docs/plan/r3/u39-config-migration.md`.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{Error, Result};

pub const BUILTIN: &str = include_str!("confevolve_rules.toml");
/// Suffix of the copy made before a rewrite.
pub const BACKUP_SUFFIX: &str = ".emrac-before-confevolve";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Removed,
    Renamed,
    /// The key stays; some values it could have are now written differently (`value_map`).
    Value,
    Judgement,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Rule {
    pub package: String,
    pub since: String,
    pub files: Vec<String>,
    pub key: String,
    pub kind: Kind,
    /// Only a setting inside this section: an INI `[name]`, a brace block `name {` or a Lua table
    /// `name = {`; `a.b` for a nested one, `""` for the top level. No `section`: anywhere.
    #[serde(default)]
    pub section: Option<String>,
    #[serde(default)]
    pub to: Option<String>,
    /// For `kind = "value"`: the values that changed, and what each is now.
    #[serde(default)]
    pub value_map: Option<BTreeMap<String, String>>,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub link: Option<String>,
}

/// A program's own check of a config file (`pacman-conf --config FILE`, `sshd -t -f FILE`):
/// upstream's statement of what this version no longer accepts, so it never goes stale.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Verifier {
    pub package: String,
    pub files: Vec<String>,
    /// The program and its arguments; `{file}` is replaced by the file being checked.
    pub command: Vec<String>,
    #[serde(default)]
    pub note: String,
    /// Output lines that contain any of these are not findings (a checker that names the file
    /// in a success line, or in a debug line).
    #[serde(default)]
    pub ignore: Vec<String>,
}

#[derive(Deserialize)]
struct Table {
    #[serde(default)]
    rule: Vec<Rule>,
    #[serde(default)]
    verifier: Vec<Verifier>,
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
        match (self.kind, &self.value_map) {
            (Kind::Value, Some(m)) if !m.is_empty() && m.len() <= 64 => {
                let ok =
                    |v: &str| !v.is_empty() && v.len() <= 80 && !v.chars().any(|c| c.is_control());
                if let Some((a, b)) = m.iter().find(|(a, b)| !ok(a) || !ok(b)) {
                    return bad(format!("the value change '{a}' to '{b}' is empty, too long or has control characters"));
                }
            }
            (Kind::Value, _) => {
                return bad("a value change needs a `value_map` of one to 64 values".into())
            }
            (_, Some(_)) => return bad("only a value change has `value_map`".into()),
            _ => {}
        }
        if let Some(s) = &self.section {
            if !s.is_empty() && !plain(s, "._-:") {
                return bad(format!(
                    "'{s}' is not a plain section name (a.b for a nested one)"
                ));
            }
        }
        Ok(())
    }
}

impl Verifier {
    fn validate(&self) -> Result<()> {
        let bad = |why: String| {
            Err(Error::Confevolve(format!(
                "verifier for {}: {why}",
                self.package
            )))
        };
        if !plain(&self.package, "@._+-") {
            return bad("the package name is not plain".into());
        }
        let Some(program) = self.command.first() else {
            return bad("no command".into());
        };
        if !plain(program, "._+-/") || program.contains("..") {
            return bad(format!("'{program}' is not a plain program name or path"));
        }
        if self.command.iter().any(|a| a.contains('\0'))
            || !self.command.iter().any(|a| a.contains("{file}"))
        {
            return bad("the command must name the file with {file}".into());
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
        if self
            .ignore
            .iter()
            .any(|i| i.is_empty() || i.len() > 80 || i.contains('\0'))
        {
            return bad("an ignore text must be 1 to 80 characters".into());
        }
        Ok(())
    }
}

/// Rules and verifiers from a table's text, every one validated.
pub fn parse_all(text: &str) -> Result<(Vec<Rule>, Vec<Verifier>)> {
    let table: Table =
        toml::from_str(text).map_err(|e| Error::Confevolve(format!("migration table: {e}")))?;
    for r in &table.rule {
        r.validate()?;
    }
    for v in &table.verifier {
        v.validate()?;
    }
    Ok((table.rule, table.verifier))
}

/// Rules from a table's text, every one validated.
pub fn parse(text: &str) -> Result<Vec<Rule>> {
    Ok(parse_all(text)?.0)
}

/// The shipped rules and verifiers and the user's (`~/.config/emrac/migrations/*.toml`, in name
/// order). A user table that does not parse is an error that names it, not silently skipped.
pub fn load_all(home: &Path) -> Result<(Vec<Rule>, Vec<Verifier>)> {
    let (mut rules, mut verifiers) = parse_all(BUILTIN)?;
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
            let (r, v) =
                parse_all(&text).map_err(|e| Error::Confevolve(format!("{}: {e}", f.display())))?;
            rules.extend(r);
            verifiers.extend(v);
        }
    }
    Ok((rules, verifiers))
}

/// The rules only.
pub fn load(home: &Path) -> Result<Vec<Rule>> {
    Ok(load_all(home)?.0)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub rule: Rule,
    pub file: PathBuf,
    /// 1-based.
    pub line: usize,
    pub text: String,
    /// The section the setting is in (`""` at the top level, `a.b` when nested).
    pub section: String,
    /// The setting's value as the reader sees it (without an inline comment).
    pub value: String,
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

/// One setting of a config file, with where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Setting {
    /// 1-based.
    pub line: usize,
    /// `""` at the top level, the name of the INI section or block, `a.b` when nested.
    pub section: String,
    pub key: String,
    /// What follows the key (and an `=`), without an inline comment or, inside a block, a
    /// trailing comma; empty for a bare key.
    pub value: String,
    /// Byte offset of the key in its line.
    pub key_start: usize,
    /// Byte range of the value in its line; `None` for a bare key.
    pub value_span: Option<(usize, usize)>,
}

/// `name {` or `name = {`: the name, when the line only opens a block.
fn block_open(t: &str) -> Option<&str> {
    let t = t.trim_end();
    let head = t.strip_suffix('{')?.trim_end();
    let head = head.strip_suffix('=').unwrap_or(head).trim_end();
    let ok = !head.is_empty()
        && head
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-:".contains(c));
    ok.then_some(head)
}

/// The settings of a file as a reader that follows its structure sees them: INI `[headers]`,
/// brace blocks `name {` ... `}` and Lua tables `name = {` ... `}` (or `},`), nested. A block that
/// opens and closes on one line, and a line that is only a comment, are not settings.
pub fn settings(text: &str) -> Vec<Setting> {
    let mut out = Vec::new();
    let mut ini: Option<String> = None;
    let mut stack: Vec<String> = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let t = line.trim_start();
        let lead = line.len() - t.len();
        if t.is_empty() || t.starts_with('#') || t.starts_with(';') {
            continue;
        }
        if t.starts_with('[') {
            let name = t
                .trim_start_matches('[')
                .split(']')
                .next()
                .unwrap_or("")
                .trim();
            ini = Some(name.to_string());
            stack.clear();
            continue;
        }
        if t.starts_with('}') {
            stack.pop();
            continue;
        }
        if let Some(name) = block_open(t) {
            stack.push(name.to_string());
            continue;
        }
        let key_end = t
            .find(|c: char| c.is_whitespace() || c == '=')
            .unwrap_or(t.len());
        if key_end == 0 {
            continue; // a line that starts with `=`
        }
        let mut pos = lead + key_end;
        let skip_ws = |p: usize| p + line[p..].len() - line[p..].trim_start().len();
        pos = skip_ws(pos);
        if line[pos..].starts_with('=') {
            pos = skip_ws(pos + 1);
        }
        // an inline comment is a `#` after whitespace; a `#` inside a value (a colour) stays
        let rest = &line[pos..];
        let mut end = rest.len();
        let mut prev_space = false;
        for (k, c) in rest.char_indices() {
            if c == '#' && prev_space {
                end = k;
                break;
            }
            prev_space = c.is_whitespace();
        }
        let mut value = rest[..end].trim_end();
        if !stack.is_empty() && value.ends_with(',') {
            value = value[..value.len() - 1].trim_end();
        }
        let section = match (&ini, stack.is_empty()) {
            (Some(n), true) => n.clone(),
            (Some(n), false) => format!("{n}.{}", stack.join(".")),
            (None, _) => stack.join("."),
        };
        out.push(Setting {
            line: i + 1,
            section,
            key: t[..key_end].to_string(),
            value: value.to_string(),
            key_start: lead,
            value_span: (!value.is_empty()).then_some((pos, pos + value.len())),
        });
    }
    out
}

fn section_matches(rule: &Option<String>, actual: &str) -> bool {
    rule.as_deref().is_none_or(|s| s == actual)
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
            let lines: Vec<&str> = text.lines().collect();
            for s in settings(&text) {
                if s.key != rule.key || !section_matches(&rule.section, &s.section) {
                    continue;
                }
                if rule.kind == Kind::Value
                    && !rule
                        .value_map
                        .as_ref()
                        .is_some_and(|m| m.contains_key(&s.value))
                {
                    continue;
                }
                out.push(Finding {
                    rule: rule.clone(),
                    file: path.clone(),
                    line: s.line,
                    text: lines.get(s.line - 1).copied().unwrap_or("").to_string(),
                    section: s.section,
                    value: s.value,
                });
            }
        }
    }
    out
}

/// What `apply_findings` did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Applied {
    pub text: String,
    /// `(line, before, after)` for each line that changed.
    pub changed: Vec<(usize, String, String)>,
    /// Lines that were not changed: the line is not the setting that was found any more (the
    /// file changed since), or an earlier rule already changed it.
    pub skipped: Vec<usize>,
}

/// Applies the renames and value changes among `findings` to `text`, one line at a time. Each
/// finding's line is read again first and must still be that setting (same key, section and
/// value); only the key's, or the value's, characters change.
pub fn apply_findings(text: &str, findings: &[&Finding]) -> Applied {
    let found = settings(text);
    let mut lines: Vec<String> = text.split_inclusive('\n').map(String::from).collect();
    let mut changed: Vec<(usize, String, String)> = Vec::new();
    let mut skipped = Vec::new();
    for f in findings {
        if !matches!(f.rule.kind, Kind::Renamed | Kind::Value) {
            continue;
        }
        let here = found.iter().find(|s| {
            s.line == f.line
                && s.key == f.rule.key
                && section_matches(&f.rule.section, &s.section)
                && (f.rule.kind != Kind::Value || s.value == f.value)
        });
        let Some(s) = here else {
            skipped.push(f.line);
            continue;
        };
        if changed.iter().any(|(l, _, _)| *l == f.line) {
            skipped.push(f.line);
            continue;
        }
        let old = lines[s.line - 1].clone();
        let new = match f.rule.kind {
            Kind::Renamed => {
                let to = f.rule.to.as_deref().unwrap_or(&f.rule.key);
                format!(
                    "{}{}{}",
                    &old[..s.key_start],
                    to,
                    &old[s.key_start + s.key.len()..]
                )
            }
            Kind::Value => {
                let (Some((a, b)), Some(to)) = (
                    s.value_span,
                    f.rule.value_map.as_ref().and_then(|m| m.get(&s.value)),
                ) else {
                    skipped.push(f.line);
                    continue;
                };
                format!("{}{}{}", &old[..a], to, &old[b..])
            }
            _ => continue,
        };
        changed.push((
            s.line,
            old.trim_end().to_string(),
            new.trim_end().to_string(),
        ));
        lines[s.line - 1] = new;
    }
    Applied {
        text: lines.concat(),
        changed,
        skipped,
    }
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

/// One rewrite or revert, as `~/.local/share/emrac/confevolve-log.jsonl` keeps it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    /// `ce-N`.
    pub id: String,
    /// Unix seconds.
    pub time: u64,
    pub file: String,
    /// `rewrite` or `revert`.
    pub action: String,
    /// SHA-256 of the file before and after this action.
    pub before: String,
    pub after: String,
    /// The settings renamed (for a rewrite).
    pub keys: Vec<String>,
}

pub fn log_path(home: &Path) -> PathBuf {
    home.join(".local/share/emrac/confevolve-log.jsonl")
}

fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub fn read_log(path: &Path) -> Vec<Record> {
    fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect()
}

fn append(path: &Path, record: &Record) -> Result<()> {
    use std::io::Write;
    let err = |e: std::io::Error| Error::Confevolve(format!("{}: {e}", path.display()));
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(err)?;
    }
    let mut f = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(err)?;
    writeln!(f, "{}", serde_json::to_string(record).unwrap()).map_err(err)
}

fn next_id(records: &[Record]) -> String {
    let n = records
        .iter()
        .filter_map(|r| r.id.strip_prefix("ce-")?.parse::<u64>().ok())
        .max()
        .unwrap_or(0);
    format!("ce-{}", n + 1)
}

/// Writes `new` over `file` (a copy is kept beside it) and records the change in `log`.
pub fn rewrite(file: &Path, new: &str, keys: &[String], log: &Path, now: u64) -> Result<Record> {
    let before =
        fs::read(file).map_err(|e| Error::Confevolve(format!("{}: {e}", file.display())))?;
    write_with_backup(file, new)?;
    let records = read_log(log);
    let record = Record {
        id: next_id(&records),
        time: now,
        file: file.display().to_string(),
        action: "rewrite".into(),
        before: hash(&before),
        after: hash(new.as_bytes()),
        keys: keys.to_vec(),
    };
    append(log, &record)?;
    Ok(record)
}

/// Puts the copy made before the last rewrite of `file` back, only if the file is still exactly
/// as that rewrite left it: edits made since are never silently discarded.
pub fn revert(file: &Path, log: &Path, now: u64) -> Result<Record> {
    let name = file.display().to_string();
    let records = read_log(log);
    let last = records.iter().rev().find(|r| r.file == name);
    let Some(last) = last.filter(|r| r.action == "rewrite") else {
        return Err(Error::Confevolve(format!(
            "emrac has no rewrite of {name} to revert (the last action on it was {})",
            last.map_or("none", |r| r.action.as_str())
        )));
    };
    let now_bytes = fs::read(file).map_err(|e| Error::Confevolve(format!("{name}: {e}")))?;
    if hash(&now_bytes) != last.after {
        return Err(Error::Confevolve(format!(
            "{name} has changed since emrac rewrote it ({}); reverting would discard those edits. The copy from before is {}",
            last.id,
            backup_path(file).display()
        )));
    }
    let backup = backup_path(file);
    let original = fs::read(&backup)
        .map_err(|_| Error::Confevolve(format!("the copy {} is gone", backup.display())))?;
    if hash(&original) != last.before {
        return Err(Error::Confevolve(format!(
            "the copy {} is not the file emrac rewrote; it is left alone",
            backup.display()
        )));
    }
    fs::copy(&backup, file).map_err(|e| Error::Confevolve(format!("{name}: {e}")))?;
    let _ = fs::remove_file(&backup);
    let record = Record {
        id: next_id(&records),
        time: now,
        file: name,
        action: "revert".into(),
        before: last.after.clone(),
        after: last.before.clone(),
        keys: Vec::new(),
    };
    append(log, &record)?;
    Ok(record)
}

/// What a verifier says about one file: the lines that name it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    pub package: String,
    pub file: PathBuf,
    pub lines: Vec<String>,
}

const CHECK_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);
const CHECK_OUTPUT_CAP: u64 = 64 * 1024;

/// The command line for `verifier` on `file`. Under `sandbox` the whole filesystem is mapped
/// read-only, with a private `/dev`, and there is no network.
pub fn command_for(verifier: &Verifier, file: &Path, sandbox: bool) -> Vec<String> {
    let f = file.display().to_string();
    let mut cmd: Vec<String> = if sandbox {
        [
            "bwrap",
            "--ro-bind",
            "/",
            "/",
            "--dev",
            "/dev",
            "--unshare-net",
            "--unshare-pid",
            "--die-with-parent",
            "--",
        ]
        .map(String::from)
        .to_vec()
    } else {
        Vec::new()
    };
    cmd.extend(verifier.command.iter().map(|a| a.replace("{file}", &f)));
    cmd
}

/// Whether the sandbox works here: bubblewrap is on `PATH` and can start a read-only,
/// no-network namespace (a container without user namespaces has `bwrap` that cannot).
/// Checkers are not run without it. Tried once.
pub fn sandbox_available() -> bool {
    static WORKS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *WORKS.get_or_init(|| {
        std::process::Command::new("bwrap")
            .args([
                "--ro-bind",
                "/",
                "/",
                "--dev",
                "/dev",
                "--unshare-net",
                "--unshare-pid",
                "--",
            ])
            .arg("true")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    })
}

/// The output lines that name `file`: a checker's unrelated complaints (a missing host key) are not
/// about the file and are left out.
pub fn lines_about(output: &str, file: &Path, ignore: &[String]) -> Vec<String> {
    let f = file.display().to_string();
    output
        .lines()
        .filter(|l| l.contains(&f) && !ignore.iter().any(|i| l.contains(i.as_str())))
        .map(|l| l.trim().to_string())
        .collect()
}

fn drain(mut r: impl std::io::Read + Send + 'static) -> std::thread::JoinHandle<String> {
    std::thread::spawn(move || {
        use std::io::Read as _;
        let mut kept = Vec::new();
        let _ = (&mut r).take(CHECK_OUTPUT_CAP).read_to_end(&mut kept);
        let _ = std::io::copy(&mut r, &mut std::io::sink());
        String::from_utf8_lossy(&kept).into_owned()
    })
}

/// Runs the checker on `file` (read-only, minimal environment, a timeout, output capped) and
/// returns the lines about the file. `None`: the program is not here, or did not finish in time.
pub fn run_verifier(
    verifier: &Verifier,
    file: &Path,
    sandbox: bool,
    timeout: std::time::Duration,
) -> Option<Vec<String>> {
    use std::process::{Command, Stdio};
    let cmd = command_for(verifier, file, sandbox);
    let mut child = Command::new(&cmd[0])
        .args(&cmd[1..])
        .env_clear()
        .env("PATH", "/usr/bin:/usr/sbin:/bin:/sbin")
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    let out = drain(child.stdout.take()?);
    let err = drain(child.stderr.take()?);
    let deadline = std::time::Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if std::time::Instant::now() < deadline => {
                std::thread::sleep(std::time::Duration::from_millis(20))
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
    let text = format!(
        "{}\n{}",
        out.join().unwrap_or_default(),
        err.join().unwrap_or_default()
    );
    Some(lines_about(&text, file, &verifier.ignore))
}

/// All checks: for each verifier whose package is installed and each of its files that exists,
/// always inside the sandbox. Without bubblewrap nothing is run (see `sandbox_available`).
pub fn check_all(
    verifiers: &[Verifier],
    home: &Path,
    installed: &dyn Fn(&str) -> Option<String>,
) -> Vec<Check> {
    if !sandbox_available() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for v in verifiers {
        if installed(&v.package).is_none() {
            continue;
        }
        for f in &v.files {
            let path = expand(f, home);
            if !path.is_file() {
                continue;
            }
            if let Some(lines) = run_verifier(v, &path, true, CHECK_TIMEOUT) {
                if !lines.is_empty() {
                    out.push(Check {
                        package: v.package.clone(),
                        file: path,
                        lines,
                    });
                }
            }
        }
    }
    out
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
        let log = d.join("log.jsonl");
        let rec = rewrite(&f, "new = 1\n", &["old".to_string()], &log, 10).unwrap();
        assert_eq!((rec.id.as_str(), rec.action.as_str()), ("ce-1", "rewrite"));
        assert_eq!(fs::read_to_string(&f).unwrap(), "new = 1\n");
        assert_eq!(fs::read_to_string(backup_path(&f)).unwrap(), "old = 1\n");
        assert_eq!(
            fs::metadata(&f).unwrap().permissions().mode() & 0o777,
            0o640
        );
        assert!(!d.join("c.conf.emrac-new").exists());
        let back = revert(&f, &log, 20).unwrap();
        assert_eq!((back.id.as_str(), back.action.as_str()), ("ce-2", "revert"));
        assert_eq!(fs::read_to_string(&f).unwrap(), "old = 1\n");
        assert!(!backup_path(&f).exists());
        assert!(revert(&f, &log, 30).is_err(), "nothing left to revert");
        assert_eq!(read_log(&log).len(), 2);

        // an edit made after the rewrite is never discarded
        rewrite(&f, "new = 1\n", &["old".to_string()], &log, 40).unwrap();
        fs::write(&f, "new = 1\nmine = 2\n").unwrap();
        let e = revert(&f, &log, 50).unwrap_err().to_string();
        assert!(e.contains("changed since"), "{e}");
        assert_eq!(fs::read_to_string(&f).unwrap(), "new = 1\nmine = 2\n");
        // a file emrac never rewrote has nothing to revert
        let other = d.join("other.conf");
        fs::write(&other, "x\n").unwrap();
        assert!(revert(&other, &log, 60)
            .unwrap_err()
            .to_string()
            .contains("no rewrite"));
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

    fn verifier(command: &[&str]) -> Verifier {
        Verifier {
            package: "foo".into(),
            files: vec!["/etc/foo.conf".into()],
            command: command.iter().map(|s| s.to_string()).collect(),
            note: String::new(),
            ignore: Vec::new(),
        }
    }

    #[test]
    fn the_shipped_verifiers_parse_and_a_bad_one_is_refused() {
        let (_, v) = parse_all(BUILTIN).unwrap();
        assert!(
            v.iter().any(|v| v.package == "pacman") && v.iter().any(|v| v.package == "openssh")
        );
        let wrap = |cmd: &str, files: &str| {
            format!("[[verifier]]\npackage = \"foo\"\nfiles = {files}\ncommand = {cmd}\n")
        };
        assert!(parse_all(&wrap("[\"foo\", \"{file}\"]", "[\"/etc/f\"]")).is_ok());
        for bad in [
            wrap("[]", "[\"/etc/f\"]"),
            wrap("[\"foo\"]", "[\"/etc/f\"]"),
            wrap("[\"fo o\", \"{file}\"]", "[\"/etc/f\"]"),
            wrap("[\"../foo\", \"{file}\"]", "[\"/etc/f\"]"),
            wrap("[\"foo\", \"{file}\"]", "[]"),
            wrap("[\"foo\", \"{file}\"]", "[\"relative\"]"),
        ] {
            assert!(parse_all(&bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_command_names_the_file_and_the_sandbox_cuts_the_network() {
        let v = verifier(&["foo", "--config={file}", "-t"]);
        assert_eq!(
            command_for(&v, Path::new("/etc/foo.conf"), false),
            ["foo", "--config=/etc/foo.conf", "-t"]
        );
        let boxed = command_for(&v, Path::new("/etc/foo.conf"), true);
        assert_eq!(&boxed[..4], ["bwrap", "--ro-bind", "/", "/"]);
        assert!(
            !boxed.contains(&"--dev-bind".to_string()),
            "never a writable bind"
        );
        assert!(boxed.contains(&"--unshare-net".to_string()));
        assert!(boxed.contains(&"--".to_string()) && boxed.last().unwrap() == "-t");
    }

    #[test]
    fn only_the_lines_that_name_the_file_are_kept() {
        let out = "pacman: warning: config file /etc/p.conf, line 2: directive 'SyncFirst' not recognized\nsshd: no hostkeys available\n  /etc/p.conf: line 9: Bad option  \n";
        assert_eq!(
            lines_about(out, Path::new("/etc/p.conf"), &[]),
            ["pacman: warning: config file /etc/p.conf, line 2: directive 'SyncFirst' not recognized", "/etc/p.conf: line 9: Bad option"]
        );
        assert!(lines_about("", Path::new("/etc/p.conf"), &[]).is_empty());
    }

    #[test]
    fn a_checker_is_run_with_the_file_and_its_complaints_about_it_come_back() {
        let v = verifier(&[
            "sh",
            "-c",
            "echo \"$0: line 2: Bad option\" >&2; echo unrelated >&2; echo \"stdout $0\"",
            "{file}",
        ]);
        let got = run_verifier(
            &v,
            Path::new("/etc/foo.conf"),
            false,
            std::time::Duration::from_secs(5),
        )
        .unwrap();
        assert_eq!(
            got,
            ["stdout /etc/foo.conf", "/etc/foo.conf: line 2: Bad option"]
        );
    }

    #[test]
    fn a_checker_that_hangs_is_killed_and_one_that_is_missing_is_none() {
        let v = verifier(&["sh", "-c", "sleep 30; echo $0", "{file}"]);
        let t = std::time::Instant::now();
        assert!(run_verifier(
            &v,
            Path::new("/etc/foo.conf"),
            false,
            std::time::Duration::from_millis(200)
        )
        .is_none());
        assert!(
            t.elapsed() < std::time::Duration::from_secs(5),
            "killed at the timeout"
        );
        let missing = verifier(&["emrac-no-such-program-zz", "{file}"]);
        assert!(run_verifier(
            &missing,
            Path::new("/etc/foo.conf"),
            false,
            std::time::Duration::from_secs(1)
        )
        .is_none());
    }

    #[test]
    fn a_checker_runs_with_a_clean_environment() {
        let v = verifier(&[
            "sh",
            "-c",
            "echo \"$0 secret=[$EMRAC_TEST_SECRET]\"",
            "{file}",
        ]);
        std::env::set_var("EMRAC_TEST_SECRET", "leaked");
        let got = run_verifier(
            &v,
            Path::new("/etc/foo.conf"),
            false,
            std::time::Duration::from_secs(5),
        )
        .unwrap();
        assert_eq!(got, ["/etc/foo.conf secret=[]"]);
    }

    #[test]
    fn checks_skip_packages_that_are_not_installed_and_files_that_are_missing() {
        let v = vec![verifier(&["sh", "-c", "echo $0", "{file}"])];
        let none = |_: &str| None;
        assert!(
            check_all(&v, Path::new("/h"), &none).is_empty(),
            "not installed"
        );
        let some = |_: &str| Some("1".to_string());
        assert!(
            check_all(&v, Path::new("/h"), &some).is_empty()
                || !Path::new("/etc/foo.conf").exists(),
            "file missing"
        );
    }

    #[test]
    fn inside_the_sandbox_a_checker_cannot_write_to_the_users_files() {
        if !sandbox_available() {
            return;
        }
        let d = scratch("sandbox");
        let f = d.join("c.conf");
        fs::write(&f, "x\n").unwrap();
        let v = verifier(&[
            "sh",
            "-c",
            "if { echo changed > \"$0\"; } 2>/dev/null; then echo \"$0: WROTE\" >&2; else echo \"$0: write refused\" >&2; fi; if touch \"$0.new\" 2>/dev/null; then echo \"$0: CREATED\" >&2; fi",
            "{file}",
        ]);
        let got = run_verifier(&v, &f, true, std::time::Duration::from_secs(10));
        let Some(got) = got else { return }; // the sandbox could not start here (no user namespaces)
        assert_eq!(got, [format!("{}: write refused", f.display())]);
        assert_eq!(fs::read_to_string(&f).unwrap(), "x\n");
        assert!(!d.join("c.conf.new").exists());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn the_shipped_hyprland_rules_find_the_options_the_053_notes_name() {
        let rules = parse(BUILTIN).unwrap();
        let conf = "misc {\n    new_window_takes_over_fullscreen = 1\n}\nmaster {\n    inherit_fullscreen = true\n}\nwindowrulev2 = float, class:foo\n# windowrulev2 = old\nwindowrule = float, foo\n";
        let read = |p: &Path| {
            p.ends_with(".config/hypr/hyprland.conf")
                .then(|| conf.to_string())
        };
        let at = |v: &'static str| move |p: &str| (p == "hyprland").then(|| v.to_string());
        let found = scan(&rules, Path::new("/h"), &at("0.53.0-1"), &read);
        let keys: Vec<(&str, usize)> = found
            .iter()
            .map(|f| (f.rule.key.as_str(), f.line))
            .collect();
        assert_eq!(
            keys,
            [
                ("windowrulev2", 7),
                ("new_window_takes_over_fullscreen", 2),
                ("inherit_fullscreen", 5)
            ]
        );
        assert!(
            found.iter().all(|f| f.rule.kind == Kind::Judgement),
            "never rewritten"
        );
        assert!(
            scan(&rules, Path::new("/h"), &at("0.52.2-1"), &read).is_empty(),
            "before 0.53.0"
        );
        assert!(
            scan(&rules, Path::new("/h"), &|_: &str| None, &read).is_empty(),
            "not installed"
        );
    }

    #[test]
    fn lines_a_verifier_says_to_ignore_are_not_findings() {
        let out = "nginx: the configuration file /e/n.conf syntax is ok\n[emerg] unknown directive \"x\" in /e/n.conf:3\nnginx: configuration file /e/n.conf test failed\nDEBUG: User-specified config location: '/e/n.conf'\n";
        let ignore: Vec<String> = [
            "syntax is ok",
            "test failed",
            "User-specified config location",
        ]
        .map(String::from)
        .to_vec();
        assert_eq!(
            lines_about(out, Path::new("/e/n.conf"), &ignore),
            ["[emerg] unknown directive \"x\" in /e/n.conf:3"]
        );
        assert_eq!(lines_about(out, Path::new("/e/n.conf"), &[]).len(), 4);
        let long = format!("[[verifier]]\npackage = \"foo\"\nfiles = [\"/etc/f\"]\ncommand = [\"foo\", \"{{file}}\"]\nignore = [\"{}\"]\n", "x".repeat(81));
        assert!(parse_all(&long).is_err());
    }

    fn at(text: &str, line: usize) -> Setting {
        settings(text)
            .into_iter()
            .find(|s| s.line == line)
            .unwrap_or_else(|| panic!("no setting on line {line}"))
    }

    #[test]
    fn the_reader_follows_ini_headers_brace_blocks_and_lua_tables() {
        let text = "top = 1\n[options]\nHoldPkg = pacman\n[core]\nInclude = /etc/m\n";
        assert_eq!(at(text, 1).section, "");
        assert_eq!(at(text, 3).section, "options");
        assert_eq!(at(text, 5).section, "core");
        // brace blocks, nested; a block's closing brace leaves it
        let conf = "misc {\n    a = 1\n    inner {\n        b = 2\n    }\n    c = 3\n}\nd = 4\n";
        assert_eq!(at(conf, 2).section, "misc");
        assert_eq!(at(conf, 4).section, "misc.inner");
        assert_eq!(at(conf, 6).section, "misc");
        assert_eq!(at(conf, 8).section, "");
        // Lua tables, with the trailing commas and `},`
        let lua = "hl.config({\n  misc = {\n    new_window = 1,\n    x = { y = 2 },\n  },\n  general = {\n    gaps = 5,\n  },\n})\n";
        assert_eq!(at(lua, 3).section, "misc", "{:?}", settings(lua));
        assert_eq!(
            at(lua, 3).value,
            "1",
            "the trailing comma is not part of the value"
        );
        assert_eq!(at(lua, 7).section, "general");
    }

    #[test]
    fn comments_bare_keys_inline_comments_and_colours_are_read_right() {
        let text = "# a = 1\n; b = 2\nBare\nkey = value   # why\ncolor = #ffffff\ncol2 = rgba(1a1a1aee) # note\n\n  spaced=  tight\nPort 22\r\n";
        assert!(
            settings(text).iter().all(|s| s.key != "a" && s.key != "b"),
            "comments are not settings"
        );
        let bare = at(text, 3);
        assert_eq!(
            (bare.key.as_str(), bare.value.as_str(), bare.value_span),
            ("Bare", "", None)
        );
        assert_eq!(at(text, 4).value, "value", "an inline comment is cut");
        assert_eq!(at(text, 5).value, "#ffffff", "a # inside a value stays");
        assert_eq!(at(text, 6).value, "rgba(1a1a1aee)");
        let sp = at(text, 8);
        assert_eq!(
            (sp.key.as_str(), sp.value.as_str(), sp.key_start),
            ("spaced", "tight", 2)
        );
        let line = "  spaced=  tight";
        let (a, b) = sp.value_span.unwrap();
        assert_eq!(&line[a..b], "tight");
        assert_eq!(at(text, 9).value, "22", "CRLF and key value without an =");
    }

    #[test]
    fn unbalanced_braces_never_panic_and_never_go_below_the_top_level() {
        for text in [
            "}\n}\na = 1\n",
            "a {\n b {\n c = 1\n",
            "= x\n{\n}\n",
            "[\nk = 1\n",
            "[[x]]\nk = 1\n",
            "",
        ] {
            let _ = settings(text); // must not panic
        }
        assert_eq!(at("}\n}\na = 1\n", 3).section, "");
        assert_eq!(at("[[tool]]\nk = 1\n", 2).section, "tool");
    }

    fn rules_from(extra: &str) -> Vec<Rule> {
        parse(&format!("[[rule]]\npackage = \"foo\"\nsince = \"1.0\"\nfiles = [\"~/.config/foo.conf\"]\nnote = \"n\"\n{extra}\n")).unwrap()
    }

    fn found(rules: &[Rule], text: &'static str) -> Vec<Finding> {
        scan(
            rules,
            Path::new("/h"),
            &|_: &str| Some("2.0".into()),
            &move |p: &Path| p.ends_with(".config/foo.conf").then(|| text.to_string()),
        )
    }

    #[test]
    fn a_section_rule_finds_its_key_in_its_section_only() {
        let text = "gone = 0\n[options]\ngone = 1\n[other]\ngone = 2\n";
        let anywhere = found(&rules_from("key = \"gone\"\nkind = \"removed\""), text);
        assert_eq!(
            anywhere.iter().map(|f| f.line).collect::<Vec<_>>(),
            [1, 3, 5],
            "no section: anywhere, as before"
        );
        let only = found(
            &rules_from("section = \"options\"\nkey = \"gone\"\nkind = \"removed\""),
            text,
        );
        assert_eq!(
            only.iter()
                .map(|f| (f.line, f.section.as_str()))
                .collect::<Vec<_>>(),
            [(3, "options")]
        );
        let top = found(
            &rules_from("section = \"\"\nkey = \"gone\"\nkind = \"removed\""),
            text,
        );
        assert_eq!(
            top.iter().map(|f| f.line).collect::<Vec<_>>(),
            [1],
            "the empty section is the top level"
        );
        let nested = found(
            &rules_from("section = \"a.b\"\nkey = \"k\"\nkind = \"removed\""),
            "a {\n b {\n  k = 1\n }\n k = 2\n}\nk = 3\n",
        );
        assert_eq!(nested.iter().map(|f| f.line).collect::<Vec<_>>(), [3]);
    }

    #[test]
    fn a_value_rule_finds_only_the_values_it_maps() {
        let r = rules_from(
            "key = \"vfr\"\nkind = \"value\"\nvalue_map = { \"1\" = \"true\", \"0\" = \"false\" }",
        );
        let f = found(&r, "vfr = 1\nvfr = 2\nvfr = 0 # off\nother = 1\n");
        assert_eq!(
            f.iter()
                .map(|f| (f.line, f.value.as_str()))
                .collect::<Vec<_>>(),
            [(1, "1"), (3, "0")],
            "2 is not mapped"
        );
    }

    #[test]
    fn applying_changes_only_the_key_or_the_value_and_keeps_the_rest_of_the_line() {
        let text = "[options]\n  gone = 1   # keep me\nvfr =   1   # c\nvfr = 7\n[x]\ngone = 2\n";
        let mut rules =
            rules_from("section = \"options\"\nkey = \"gone\"\nkind = \"renamed\"\nto = \"new\"");
        rules.extend(rules_from(
            "key = \"vfr\"\nkind = \"value\"\nvalue_map = { \"1\" = \"true\" }",
        ));
        let f = found(&rules, Box::leak(text.to_string().into_boxed_str()));
        let refs: Vec<&Finding> = f.iter().collect();
        let out = apply_findings(text, &refs);
        assert_eq!(
            out.text,
            "[options]\n  new = 1   # keep me\nvfr =   true   # c\nvfr = 7\n[x]\ngone = 2\n"
        );
        assert_eq!(out.changed.len(), 2);
        assert_eq!(
            out.changed[0],
            (
                2,
                "  gone = 1   # keep me".to_string(),
                "  new = 1   # keep me".to_string()
            )
        );
        assert!(out.skipped.is_empty());
    }

    #[test]
    fn a_line_that_changed_since_it_was_found_is_skipped_not_guessed() {
        let rules = rules_from("key = \"vfr\"\nkind = \"value\"\nvalue_map = { \"1\" = \"true\" }");
        let f = found(&rules, "vfr = 1\n");
        let refs: Vec<&Finding> = f.iter().collect();
        for changed in ["vfr = 2\n", "# vfr = 1\n", "other = 1\n", "\n"] {
            let out = apply_findings(changed, &refs);
            assert_eq!(out.text, changed, "nothing is written");
            assert_eq!(out.skipped, [1]);
        }
        // two rules on one line: the first wins, the second is skipped
        let mut both = rules_from("key = \"vfr\"\nkind = \"renamed\"\nto = \"vfr2\"");
        both.extend(rules);
        let f2 = found(&both, "vfr = 1\n");
        let refs2: Vec<&Finding> = f2.iter().collect();
        let out = apply_findings("vfr = 1\n", &refs2);
        assert_eq!((out.changed.len(), out.skipped.len()), (1, 1));
    }

    #[test]
    fn the_new_fields_are_validated_like_the_old_ones() {
        let ok = |extra: &str| {
            parse(&format!("[[rule]]\npackage = \"foo\"\nsince = \"1\"\nfiles = [\"~/f\"]\nkey = \"k\"\n{extra}\n")).is_ok()
        };
        assert!(ok("kind = \"value\"\nvalue_map = { \"1\" = \"true\" }"));
        assert!(ok("kind = \"removed\"\nsection = \"a.b\""));
        assert!(ok("kind = \"removed\"\nsection = \"\""));
        assert!(!ok("kind = \"value\""), "a value change needs a map");
        assert!(!ok("kind = \"value\"\nvalue_map = {}"), "an empty map");
        assert!(
            !ok("kind = \"value\"\nvalue_map = { \"1\" = \"true\" }\nto = \"x\""),
            "a value change has no `to`"
        );
        assert!(
            !ok("kind = \"removed\"\nvalue_map = { \"1\" = \"true\" }"),
            "only a value change has a map"
        );
        assert!(
            !ok("kind = \"value\"\nvalue_map = { \"\" = \"true\" }"),
            "an empty value"
        );
        assert!(
            !ok("kind = \"value\"\nvalue_map = { \"1\" = \"a\\nb\" }"),
            "a control character"
        );
        assert!(
            !ok("kind = \"removed\"\nsection = \"a b\""),
            "a section with a space"
        );
        assert!(!ok("kind = \"removed\"\nsection = \"../x\""));
    }

    #[test]
    fn the_shipped_rules_are_section_aware() {
        let rules = parse(BUILTIN).unwrap();
        let conf = "dwindle {\n    inherit_fullscreen = true\n}\nmaster {\n    inherit_fullscreen = true\n}\nmisc {\n    new_window_takes_over_fullscreen = 1\n}\n";
        let read = |p: &Path| {
            p.ends_with(".config/hypr/hyprland.conf")
                .then(|| conf.to_string())
        };
        let f = scan(
            &rules,
            Path::new("/h"),
            &|p: &str| (p == "hyprland").then(|| "0.53.0-1".to_string()),
            &read,
        );
        let got: Vec<(&str, usize)> = f.iter().map(|f| (f.rule.key.as_str(), f.line)).collect();
        assert_eq!(
            got,
            [
                ("new_window_takes_over_fullscreen", 8),
                ("inherit_fullscreen", 5)
            ],
            "dwindle's is not reported"
        );
        // pacman.conf: the options section only
        let pacman = "[options]\nSyncFirst = x\n[repo]\nSyncFirst = y\n";
        let f = scan(
            &rules,
            Path::new("/h"),
            &|p: &str| (p == "pacman").then(|| "7.0".to_string()),
            &|p: &Path| (p == Path::new("/etc/pacman.conf")).then(|| pacman.to_string()),
        );
        assert_eq!(f.iter().map(|f| f.line).collect::<Vec<_>>(), [2]);
    }
}
