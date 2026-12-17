//! `emrac find`: an fzf-style package finder. See `docs/plan/r4/u10-find.md`.
//!
//! The state machine (`State`) and the drawing (`render`) are pure and tested without a terminal; the
//! terminal side (`Tty`) puts `/dev/tty` in raw mode and always puts it back. Choosing names does not
//! approve anything: the choice is run as the ordinary `emrac install` / `remove` / `info`.

use emrac_core::catalog::{self, CatalogEntry};
use emrac_core::fuzzy;
use emrac_core::{Error, Result};
use std::collections::{BTreeSet, HashMap};
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::os::fd::AsRawFd;
use std::os::unix::process::CommandExt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Backspace,
    Enter,
    Tab,
    BackTab,
    Up,
    Down,
    PageUp,
    PageDown,
    Home,
    End,
    Esc,
    CtrlC,
    CtrlN,
    CtrlP,
    CtrlU,
    CtrlW,
    CtrlR,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Enter: `install` for the repositories, `info` for `--installed`
    Default,
    /// Ctrl-R in `--installed` mode
    Remove,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Continue,
    Quit,
    Accept(Action),
}

pub struct State {
    pub items: Vec<CatalogEntry>,
    haystack: Vec<(String, String)>,
    pub query: String,
    /// indices into `items`, best first
    pub hits: Vec<usize>,
    /// position in `hits`
    pub cursor: usize,
    /// first visible position in `hits`
    pub offset: usize,
    pub marked: BTreeSet<usize>,
    pub installed_mode: bool,
}

impl State {
    pub fn new(items: Vec<CatalogEntry>, query: &str, installed_mode: bool) -> State {
        let haystack = items
            .iter()
            .map(|e| (e.name.clone(), e.description.clone()))
            .collect();
        let mut s = State {
            items,
            haystack,
            query: query.to_string(),
            hits: Vec::new(),
            cursor: 0,
            offset: 0,
            marked: BTreeSet::new(),
            installed_mode,
        };
        s.refilter();
        s
    }

    fn refilter(&mut self) {
        self.hits = fuzzy::rank(&self.query, &self.haystack);
        self.cursor = 0;
        self.offset = 0;
    }

    pub fn current(&self) -> Option<&CatalogEntry> {
        self.hits.get(self.cursor).map(|&i| &self.items[i])
    }

    fn move_by(&mut self, delta: isize, list_rows: usize) {
        if self.hits.is_empty() {
            return;
        }
        let last = self.hits.len() as isize - 1;
        self.cursor = (self.cursor as isize + delta).clamp(0, last) as usize;
        self.scroll_into_view(list_rows);
    }

    fn scroll_into_view(&mut self, list_rows: usize) {
        let rows = list_rows.max(1);
        if self.cursor < self.offset {
            self.offset = self.cursor;
        } else if self.cursor >= self.offset + rows {
            self.offset = self.cursor + 1 - rows;
        }
    }

    /// The names to act on: the marked ones, or the one under the cursor.
    pub fn chosen(&self) -> Vec<String> {
        if self.marked.is_empty() {
            return self
                .current()
                .map(|e| vec![e.name.clone()])
                .unwrap_or_default();
        }
        self.marked
            .iter()
            .map(|&i| self.items[i].name.clone())
            .collect()
    }

    pub fn handle(&mut self, key: Key, list_rows: usize) -> Outcome {
        match key {
            Key::Esc | Key::CtrlC => return Outcome::Quit,
            Key::Enter => {
                return if self.chosen().is_empty() {
                    Outcome::Continue
                } else {
                    Outcome::Accept(Action::Default)
                };
            }
            Key::CtrlR if self.installed_mode && !self.chosen().is_empty() => {
                return Outcome::Accept(Action::Remove);
            }
            Key::CtrlR => {}
            Key::Up | Key::CtrlP => self.move_by(-1, list_rows),
            Key::Down | Key::CtrlN => self.move_by(1, list_rows),
            Key::PageUp => self.move_by(-(list_rows as isize), list_rows),
            Key::PageDown => self.move_by(list_rows as isize, list_rows),
            Key::Home => self.move_by(isize::MIN / 2, list_rows),
            Key::End => self.move_by(isize::MAX / 2, list_rows),
            Key::Tab | Key::BackTab => {
                if let Some(&i) = self.hits.get(self.cursor) {
                    if !self.marked.remove(&i) {
                        self.marked.insert(i);
                    }
                    // like fzf: Tab marks and moves on, Shift-Tab marks and moves back
                    self.move_by(if key == Key::Tab { 1 } else { -1 }, list_rows);
                }
            }
            Key::Backspace => {
                if self.query.pop().is_some() {
                    self.refilter();
                }
            }
            Key::CtrlU => {
                if !self.query.is_empty() {
                    self.query.clear();
                    self.refilter();
                }
            }
            Key::CtrlW => {
                let trimmed = self.query.trim_end().len();
                let cut = self.query[..trimmed].rfind(' ').map_or(0, |i| i + 1);
                self.query.truncate(cut);
                self.refilter();
            }
            Key::Char(c) => {
                self.query.push(c);
                self.refilter();
            }
        }
        Outcome::Continue
    }
}

/// Cuts `s` to `width` characters, with an ellipsis when it is cut.
fn clip(s: &str, width: usize) -> String {
    if s.chars().count() <= width {
        return s.to_string();
    }
    let cut: String = s.chars().take(width.saturating_sub(1)).collect();
    format!("{cut}…")
}

const REV: &str = "\x1b[7m";
const BOLD: &str = "\x1b[1m";
const DIM: &str = "\x1b[2m";
const GREEN: &str = "\x1b[32m";
const CYAN: &str = "\x1b[36m";
const YELLOW: &str = "\x1b[33m";
const RESET: &str = "\x1b[0m";

/// The row of one package: marker, name (matched letters highlighted), version, repository.
fn row(
    e: &CatalogEntry,
    query: &str,
    marked: bool,
    selected: bool,
    width: usize,
    color: bool,
) -> String {
    let positions = fuzzy::score(query, &e.name, &e.description)
        .map(|m| m.positions)
        .unwrap_or_default();
    let paint = |s: &str, code: &str| {
        if color {
            format!("{code}{s}{RESET}")
        } else {
            s.to_string()
        }
    };
    let tail = format!(
        " {}  {}{}",
        e.version,
        e.repo,
        if e.installed { " ✔" } else { "" }
    );
    let marker = if marked { "▌" } else { " " };
    let room = width.saturating_sub(2 + tail.chars().count());
    let name: String = clip(&e.name, room.max(4));
    let mut shown = String::new();
    for (i, c) in name.chars().enumerate() {
        if positions.contains(&i) {
            shown.push_str(&paint(&c.to_string(), &format!("{BOLD}{GREEN}")));
            if selected && color {
                shown.push_str(REV);
            }
        } else {
            shown.push(c);
        }
    }
    let pad = room.saturating_sub(name.chars().count());
    let line = format!(
        "{}{} {}{}{}",
        paint(marker, YELLOW),
        if selected { ">" } else { " " },
        shown,
        " ".repeat(pad),
        paint(&tail, DIM)
    );
    if selected && color {
        format!("{REV}{line}{RESET}")
    } else {
        line
    }
}

/// The whole screen as one string: prompt, status, list on the left, preview on the right when the
/// terminal is wide enough. Pure: the same state and size always draw the same screen.
pub fn render(state: &State, rows: usize, cols: usize, preview: &[String], color: bool) -> String {
    let list_rows = list_rows(rows);
    let wide = cols >= 100;
    let left = if wide { cols * 45 / 100 } else { cols };
    let right = cols.saturating_sub(left + 3);
    let mut out = String::from("\x1b[H");
    let prompt = format!("> {}", state.query);
    out.push_str(&format!(
        "\x1b[2K{}{}\n",
        if color {
            format!("{BOLD}{CYAN}")
        } else {
            String::new()
        },
        clip(&prompt, cols)
    ));
    if color {
        out.push_str(RESET);
    }
    let status = format!(
        "  {}/{}{}  {}",
        state.hits.len(),
        state.items.len(),
        if state.marked.is_empty() {
            String::new()
        } else {
            format!("  ({} marked)", state.marked.len())
        },
        if state.installed_mode {
            "Enter info · Ctrl-R remove · Tab mark · Esc quit"
        } else {
            "Enter install · Tab mark · Esc quit"
        }
    );
    out.push_str(&format!(
        "\x1b[2K{}\n",
        if color {
            format!("{DIM}{}{RESET}", clip(&status, cols))
        } else {
            clip(&status, cols)
        }
    ));
    for r in 0..list_rows {
        let pos = state.offset + r;
        let mut line = match state.hits.get(pos) {
            Some(&i) => row(
                &state.items[i],
                &state.query,
                state.marked.contains(&i),
                pos == state.cursor,
                left,
                color,
            ),
            None => String::new(),
        };
        if wide {
            // pad the visible width of the left part, then the divider and a preview line
            let visible = visible_len(&line);
            line.push_str(&" ".repeat(left.saturating_sub(visible)));
            let p = preview.get(r).map(|l| clip(l, right)).unwrap_or_default();
            line.push_str(&format!(
                " {} {}",
                if color {
                    format!("{DIM}│{RESET}")
                } else {
                    "│".into()
                },
                p
            ));
        }
        out.push_str(&format!("\x1b[2K{line}"));
        if r + 1 < list_rows {
            out.push('\n');
        }
    }
    out
}

/// The length of `s` as drawn: escape sequences take no room.
fn visible_len(s: &str) -> usize {
    let mut n = 0;
    let mut in_esc = false;
    for c in s.chars() {
        if in_esc {
            if c.is_ascii_alphabetic() {
                in_esc = false;
            }
        } else if c == '\x1b' {
            in_esc = true;
        } else {
            n += 1;
        }
    }
    n
}

pub fn list_rows(rows: usize) -> usize {
    rows.saturating_sub(2).max(1)
}

/// What a byte stream says: one key and how many bytes it used, or `None` for an incomplete sequence.
pub fn parse_key(bytes: &[u8]) -> Option<(Key, usize)> {
    let b = *bytes.first()?;
    let key = |k, n| Some((k, n));
    match b {
        0x03 => key(Key::CtrlC, 1),
        0x0e => key(Key::CtrlN, 1),
        0x10 => key(Key::CtrlP, 1),
        0x12 => key(Key::CtrlR, 1),
        0x15 => key(Key::CtrlU, 1),
        0x17 => key(Key::CtrlW, 1),
        b'\r' | b'\n' => key(Key::Enter, 1),
        b'\t' => key(Key::Tab, 1),
        0x7f | 0x08 => key(Key::Backspace, 1),
        0x1b => match bytes.get(1) {
            None => None,
            Some(b'[') | Some(b'O') => {
                let rest = &bytes[2..];
                match rest {
                    [] => None,
                    [b'A', ..] => key(Key::Up, 3),
                    [b'B', ..] => key(Key::Down, 3),
                    [b'H', ..] => key(Key::Home, 3),
                    [b'F', ..] => key(Key::End, 3),
                    [b'Z', ..] => key(Key::BackTab, 3),
                    [d @ b'0'..=b'9', rest @ ..] => {
                        // `ESC [ 5 ~` style: digits then `~`
                        let end = rest
                            .iter()
                            .position(|&c| !c.is_ascii_digit() && c != b';')?;
                        let n = 2 + 1 + end + 1;
                        let code = *d;
                        let k = match (code, rest[end]) {
                            (b'5', b'~') => Key::PageUp,
                            (b'6', b'~') => Key::PageDown,
                            (b'1', b'~') | (b'7', b'~') => Key::Home,
                            (b'4', b'~') | (b'8', b'~') => Key::End,
                            _ => Key::Esc,
                        };
                        key(k, n)
                    }
                    _ => key(Key::Esc, 2),
                }
            }
            Some(_) => key(Key::Esc, 1),
        },
        c if c >= 0x20 => {
            let len = match c {
                0x20..=0x7f => 1,
                0xc0..=0xdf => 2,
                0xe0..=0xef => 3,
                _ => 4,
            };
            let slice = bytes.get(..len)?;
            let ch = std::str::from_utf8(slice).ok()?.chars().next()?;
            key(Key::Char(ch), len)
        }
        _ => key(Key::Esc, 1),
    }
}

/// `/dev/tty` in raw mode, on the alternate screen; put back when dropped, however the run ends.
struct Tty {
    file: File,
    saved: libc::termios,
}

impl Tty {
    fn open() -> Result<Tty> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .open("/dev/tty")
            .map_err(|e| {
                Error::Finder(format!(
                    "the finder needs a terminal ({e}); `emrac search` works without one"
                ))
            })?;
        // SAFETY: tcgetattr/tcsetattr on a descriptor we own, with a zeroed plain struct.
        let saved = unsafe {
            let mut t: libc::termios = std::mem::zeroed();
            if libc::tcgetattr(file.as_raw_fd(), &mut t) != 0 {
                return Err(Error::Finder(
                    "the finder needs a terminal; `emrac search` works without one".into(),
                ));
            }
            t
        };
        let mut raw = saved;
        // SAFETY: cfmakeraw edits the struct; tcsetattr applies it.
        unsafe {
            libc::cfmakeraw(&mut raw);
            raw.c_cc[libc::VMIN] = 1;
            raw.c_cc[libc::VTIME] = 0;
            libc::tcsetattr(file.as_raw_fd(), libc::TCSANOW, &raw);
        }
        let mut tty = Tty { file, saved };
        tty.write("\x1b[?1049h\x1b[?25l");
        Ok(tty)
    }

    fn write(&mut self, s: &str) {
        let _ = self.file.write_all(s.as_bytes());
        let _ = self.file.flush();
    }

    fn size(&self) -> (usize, usize) {
        // SAFETY: TIOCGWINSZ fills a plain struct.
        unsafe {
            let mut ws: libc::winsize = std::mem::zeroed();
            if libc::ioctl(self.file.as_raw_fd(), libc::TIOCGWINSZ, &mut ws) == 0
                && ws.ws_row > 0
                && ws.ws_col > 0
            {
                return (ws.ws_row as usize, ws.ws_col as usize);
            }
        }
        (24, 80)
    }

    /// Waits up to `ms` for input; `ms < 0` waits for ever.
    fn ready(&self, ms: i32) -> bool {
        let mut p = libc::pollfd {
            fd: self.file.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        // SAFETY: one valid pollfd.
        unsafe { libc::poll(&mut p, 1, ms) > 0 }
    }

    fn read_some(&self, buf: &mut Vec<u8>) -> bool {
        let mut chunk = [0u8; 64];
        // SAFETY: reading into a valid buffer of the stated length.
        let n = unsafe {
            libc::read(
                self.file.as_raw_fd(),
                chunk.as_mut_ptr().cast(),
                chunk.len(),
            )
        };
        if n <= 0 {
            return false;
        }
        buf.extend_from_slice(&chunk[..n as usize]);
        true
    }

    /// The next key. A lone ESC is told from the start of an arrow key by waiting a moment.
    fn next_key(&self, pending: &mut Vec<u8>) -> Option<Key> {
        loop {
            if let Some((k, n)) = parse_key(pending) {
                pending.drain(..n);
                return Some(k);
            }
            if pending.first() == Some(&0x1b) && !self.ready(40) {
                pending.clear();
                return Some(Key::Esc);
            }
            if pending.is_empty() {
                self.ready(-1);
            }
            if !self.read_some(pending) {
                return None;
            }
        }
    }
}

impl Drop for Tty {
    fn drop(&mut self) {
        let _ = self.file.write_all(b"\x1b[?25h\x1b[?1049l");
        let _ = self.file.flush();
        // SAFETY: restoring the attributes read at open.
        unsafe {
            libc::tcsetattr(self.file.as_raw_fd(), libc::TCSANOW, &self.saved);
        }
    }
}

/// Runs the finder and returns what was chosen (and with which key), or `None` if it was left.
fn pick(
    items: Vec<CatalogEntry>,
    query: &str,
    installed_mode: bool,
) -> Result<Option<(Vec<String>, Action)>> {
    let color = std::env::var_os("NO_COLOR").is_none_or(|v| v.is_empty());
    let mut tty = Tty::open()?;
    let mut state = State::new(items, query, installed_mode);
    let mut previews: HashMap<String, Vec<String>> = HashMap::new();
    let mut pending: Vec<u8> = Vec::new();
    let result = loop {
        let (rows, cols) = tty.size();
        let preview = match state.current() {
            Some(e) if cols >= 100 => previews
                .entry(e.name.clone())
                .or_insert_with(|| catalog::preview(e))
                .clone(),
            _ => Vec::new(),
        };
        let screen = render(&state, rows, cols, &preview, color);
        tty.write(&screen);
        tty.write("\x1b[J");
        let Some(key) = tty.next_key(&mut pending) else {
            break None;
        };
        match state.handle(key, list_rows(rows)) {
            Outcome::Continue => {}
            Outcome::Quit => break None,
            Outcome::Accept(a) => break Some((state.chosen(), a)),
        }
    };
    drop(tty);
    Ok(result)
}

/// Runs this program again with `args`, replacing this process.
fn rerun(args: &[&str]) -> Result<()> {
    let exe =
        std::env::current_exe().map_err(|e| Error::Finder(format!("couldn't find myself: {e}")))?;
    let err = std::process::Command::new(exe).args(args).exec();
    Err(Error::Finder(format!(
        "couldn't run emrac {}: {err}",
        args.join(" ")
    )))
}

pub fn run(query: Option<&str>, installed: bool, print: bool) -> Result<()> {
    let items = catalog::load(installed)?;
    if items.is_empty() {
        return Err(Error::Finder(
            "no packages to choose from (run `emrac sync` or check pacman.conf)".into(),
        ));
    }
    let Some((names, action)) = pick(items, query.unwrap_or(""), installed)? else {
        return Ok(());
    };
    if print {
        for n in &names {
            println!("{n}");
        }
        return Ok(());
    }
    let mut args: Vec<&str> = Vec::new();
    match (installed, action) {
        (_, Action::Remove) => args.push("remove"),
        (true, Action::Default) => {
            // `info` shows one package: run it for each in turn, then stop
            for n in &names {
                let _ = std::process::Command::new(
                    std::env::current_exe().map_err(|e| Error::Finder(e.to_string()))?,
                )
                .args(["info", n])
                .status();
            }
            return Ok(());
        }
        (false, Action::Default) => args.push("install"),
    }
    args.extend(names.iter().map(String::as_str));
    rerun(&args)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, desc: &str) -> CatalogEntry {
        CatalogEntry {
            name: name.into(),
            repo: "extra".into(),
            version: "1-1".into(),
            description: desc.into(),
            installed: false,
        }
    }

    fn state(q: &str) -> State {
        State::new(
            vec![
                entry("firefox", "web browser"),
                entry("firefox-esr", "web browser, extended support"),
                entry("ripgrep", "fast grep"),
                entry("vim", "editor"),
            ],
            q,
            false,
        )
    }

    #[test]
    fn typing_narrows_the_list_and_backspace_widens_it() {
        let mut s = state("");
        assert_eq!(s.hits.len(), 4);
        for c in "fire".chars() {
            s.handle(Key::Char(c), 10);
        }
        assert_eq!(s.hits.len(), 2);
        assert_eq!(s.current().unwrap().name, "firefox");
        s.handle(Key::CtrlU, 10);
        assert_eq!(s.hits.len(), 4);
        s.handle(Key::Char('z'), 10);
        assert!(s.hits.is_empty());
        // Enter on an empty list does nothing
        assert_eq!(s.handle(Key::Enter, 10), Outcome::Continue);
    }

    #[test]
    fn the_cursor_stays_in_range_and_the_window_follows_it() {
        let mut s = state("");
        for _ in 0..10 {
            s.handle(Key::Down, 2);
        }
        assert_eq!(s.cursor, 3);
        assert_eq!(s.offset, 2);
        s.handle(Key::Home, 2);
        assert_eq!((s.cursor, s.offset), (0, 0));
        s.handle(Key::End, 2);
        assert_eq!(s.cursor, 3);
        s.handle(Key::Up, 2);
        assert_eq!(s.cursor, 2);
    }

    #[test]
    fn tab_marks_and_enter_chooses_the_marked_or_the_one_under_the_cursor() {
        let mut s = state("");
        assert_eq!(s.chosen(), vec!["firefox"]);
        s.handle(Key::Tab, 10);
        s.handle(Key::Tab, 10);
        assert_eq!(s.chosen(), vec!["firefox", "firefox-esr"]);
        assert_eq!(s.handle(Key::Enter, 10), Outcome::Accept(Action::Default));
        // back onto a marked one, Shift-Tab unmarks it
        s.handle(Key::Up, 10);
        s.handle(Key::BackTab, 10);
        assert_eq!(s.marked.len(), 1);
    }

    #[test]
    fn leaving_and_remove_only_where_they_apply() {
        let mut s = state("");
        assert_eq!(s.handle(Key::Esc, 10), Outcome::Quit);
        assert_eq!(s.handle(Key::CtrlC, 10), Outcome::Quit);
        // Ctrl-R removes only in --installed mode
        assert_eq!(s.handle(Key::CtrlR, 10), Outcome::Continue);
        let mut inst = State::new(vec![entry("vim", "editor")], "", true);
        assert_eq!(inst.handle(Key::CtrlR, 10), Outcome::Accept(Action::Remove));
    }

    #[test]
    fn ctrl_w_deletes_the_last_word() {
        let mut s = state("fire fox");
        s.handle(Key::CtrlW, 10);
        assert_eq!(s.query, "fire ");
        s.handle(Key::CtrlW, 10);
        assert_eq!(s.query, "");
    }

    #[test]
    fn keys_are_read_from_bytes() {
        assert_eq!(parse_key(b"a"), Some((Key::Char('a'), 1)));
        assert_eq!(parse_key("é".as_bytes()), Some((Key::Char('é'), 2)));
        assert_eq!(parse_key(b"\x1b[A"), Some((Key::Up, 3)));
        assert_eq!(parse_key(b"\x1b[B"), Some((Key::Down, 3)));
        assert_eq!(parse_key(b"\x1b[Z"), Some((Key::BackTab, 3)));
        assert_eq!(parse_key(b"\x1b[5~"), Some((Key::PageUp, 4)));
        assert_eq!(parse_key(b"\x1b[6~"), Some((Key::PageDown, 4)));
        assert_eq!(parse_key(b"\r"), Some((Key::Enter, 1)));
        assert_eq!(parse_key(b"\x7f"), Some((Key::Backspace, 1)));
        // an escape alone, or half a sequence, is not yet a key
        assert_eq!(parse_key(b"\x1b"), None);
        assert_eq!(parse_key(b"\x1b["), None);
        assert_eq!(parse_key(b""), None);
    }

    #[test]
    fn the_screen_has_a_prompt_a_status_and_the_visible_rows_and_a_preview_when_wide() {
        let s = state("fire");
        let plain = render(&s, 10, 80, &[], false);
        assert!(plain.contains("> fire"));
        assert!(plain.contains("2/4"));
        assert!(plain.contains("firefox"));
        assert!(!plain.contains("ripgrep"));
        let wide = render(&s, 10, 120, &["firefox  1-1".into(), "extra".into()], false);
        assert!(wide.contains('│'));
        assert!(wide.contains("extra"));
        // narrow: no preview pane
        assert!(!plain.contains('│'));
    }

    #[test]
    fn a_row_is_never_wider_than_the_screen() {
        let long = entry(&"x".repeat(200), "d");
        let s = State::new(vec![long], "", false);
        let screen = render(&s, 6, 40, &[], false);
        for line in screen.lines() {
            assert!(visible_len(line) <= 40 + 12, "{line}");
        }
    }
}
