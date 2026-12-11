//! `emrac emracfetch` (u32): the neofetch of emrac. A logo beside what
//! emrac knows about itself and this machine, in the colours of the theme. It
//! is an easter egg, so it is not in `--help`, but it is as carefully made as the
//! rest: quick (no libalpm handle), configurable in `[emracf]`, and plain when
//! piped.
//!
//! This module is the part with no I/O: the modules that can be shown, the rows
//! they make from the facts, the logos and how a logo and the rows sit side by
//! side. `commands/emracfetch.rs` reads the facts.

use crate::style::{display_width, line_width, Line, Role, Seg};

/// Every module: its name in `emracf.modules` and what it shows.
pub const MODULES: &[(&str, &str)] = &[
    ("title", "user@host, in the brand colour"),
    ("separator", "a rule under the title"),
    ("emrac", "the installed emrac, version and package release"),
    (
        "packages",
        "how many are installed, and how many are behind or orphans (as kept by `emrac status`)",
    ),
    ("repos", "the repositories pacman.conf enables"),
    ("libalpm", "the libalpm emrac was built against"),
    ("history", "transactions emrac has recorded"),
    ("upgrade", "when the last upgrade was"),
    ("news", "Arch news not yet read"),
    ("holds", "packages held back (pins)"),
    ("sandbox", "bubblewrap, which AUR builds run in"),
    ("os", "the distribution"),
    ("kernel", "the running kernel"),
    ("uptime", "how long the machine has been up"),
    ("shell", "your shell"),
    ("terminal", "your terminal"),
    ("cpu", "the processor and its cores"),
    ("memory", "memory in use"),
    ("theme", "emrac's theme, glyphs and animations"),
    (
        "speed",
        "how long emrac took to get here (the figure of the timing line)",
    ),
    ("blank", "an empty line"),
    ("colors", "the colours of the theme as blocks"),
];

/// What is shown when `emracf.modules` is empty.
pub const DEFAULT_MODULES: &str = "title,separator,emrac,packages,repos,libalpm,history,upgrade,news,holds,sandbox,os,kernel,uptime,shell,terminal,cpu,memory,theme,speed,blank,colors";

/// The modules in a list, checked: `Err` names the one that is not one.
pub fn parse_modules(list: &str) -> Result<Vec<String>, String> {
    let list = if list.trim().is_empty() {
        DEFAULT_MODULES
    } else {
        list
    };
    let mut out = Vec::new();
    for name in list.split(',').map(str::trim).filter(|n| !n.is_empty()) {
        if !MODULES.iter().any(|(m, _)| *m == name) {
            return Err(format!(
                "`{name}` is not a module (they are: {})",
                MODULES
                    .iter()
                    .map(|(m, _)| *m)
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        out.push(name.to_string());
    }
    Ok(out)
}

// ------------------------------------------------------------------- logos

/// "EMRAC" in plain ASCII, five rows (the one on the config file).
pub const LOGO_FULL: [&str; 5] = [
    r" _____   __  __   ____       _       ____ ",
    r"| ____| |  \/  | |  _ \     / \     / ___|",
    r"|  _|   | |\/| | | |_) |   / _ \   | |    ",
    r"| |___  | |  | | |  _ <   / ___ \  | |___ ",
    r"|_____| |_|  |_| |_| \_\ /_/   \_\  \____|",
];

/// The same, small, four rows.
pub const LOGO_SMALL: [&str; 4] = [
    r" ___ __  __ ___    _    ___ ",
    r"| __|  \/  | _ \  /_\  / __|",
    r"| _|| |\/| |   / / _ \| (__ ",
    r"|___|_|  |_|_|_\/_/ \_\\___|",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Logo {
    Full,
    Small,
    None,
}

impl Logo {
    pub fn parse(s: &str) -> Option<Logo> {
        match s {
            "full" => Some(Logo::Full),
            "small" => Some(Logo::Small),
            "none" => Some(Logo::None),
            _ => None,
        }
    }

    pub fn rows(self) -> &'static [&'static str] {
        match self {
            Logo::Full => &LOGO_FULL,
            Logo::Small => &LOGO_SMALL,
            Logo::None => &[],
        }
    }
}

/// The roles `emracf.logo_color` may name, besides `gradient`.
pub const LOGO_COLORS: &[(&str, Role)] = &[
    ("brand", Role::Brand),
    ("accent", Role::Accent),
    ("ok", Role::Ok),
    ("warn", Role::Warn),
    ("problem", Role::Problem),
    ("note", Role::Note),
    ("package", Role::Package),
    ("version", Role::Version),
    ("command", Role::Command),
    ("path", Role::Path),
    ("heading", Role::Heading),
];

/// `Err` when it is neither `gradient` nor one of the colours.
pub fn check_logo_color(name: &str) -> bool {
    name == "gradient" || LOGO_COLORS.iter().any(|(n, _)| *n == name)
}

/// The logo as lines in the theme's colours: `gradient` goes from the brand colour
/// to the accent down the rows, a colour name paints all of them in it.
pub fn logo_lines(logo: Logo, color: &str) -> Vec<Line> {
    let rows = logo.rows();
    let n = rows.len();
    rows.iter()
        .enumerate()
        .map(|(i, text)| {
            let role = match LOGO_COLORS.iter().find(|(name, _)| *name == color) {
                Some((_, role)) => *role,
                // the upper half in the brand colour, the lower in the accent
                None if i * 2 < n => Role::Brand,
                None => Role::Accent,
            };
            vec![Seg::new(text.to_string(), role)]
        })
        .collect()
}

// ------------------------------------------------------------------- facts

/// What emrac knows to show. A `None` is a fact that could not be read, and its
/// line is left out rather than guessed.
#[derive(Debug, Clone, Default)]
pub struct Info {
    pub user: String,
    pub host: String,
    /// `0.3.0-66`: the installed package.
    pub emrac: Option<String>,
    /// The version this binary was built as.
    pub binary_version: String,
    pub packages: Option<usize>,
    pub behind: Option<usize>,
    pub orphans: Option<usize>,
    pub repos: Vec<String>,
    pub libalpm: String,
    pub transactions: Option<usize>,
    pub last_upgrade_days: Option<u64>,
    pub news_unread: Option<usize>,
    pub holds: Option<usize>,
    pub sandbox: Option<String>,
    pub os: Option<String>,
    pub kernel: Option<String>,
    pub uptime_secs: Option<u64>,
    pub shell: Option<String>,
    pub terminal: Option<String>,
    pub cpu: Option<String>,
    pub cores: usize,
    /// Memory in use and in all, in KiB.
    pub memory: Option<(u64, u64)>,
    pub theme: String,
    pub speed_ms: f64,
}

/// One line of the information.
#[derive(Debug, Clone, PartialEq)]
pub enum Row {
    Title(String),
    Separator,
    Blank,
    Item {
        key: String,
        value: String,
        role: Role,
    },
    Colors,
}

fn item(key: &str, value: String, role: Role) -> Row {
    Row::Item {
        key: key.to_string(),
        value,
        role,
    }
}

/// `3 days, 4 hours`, `5 hours, 12 min`, `7 min`.
pub fn uptime_words(secs: u64) -> String {
    let (d, h, m) = (secs / 86_400, secs % 86_400 / 3600, secs % 3600 / 60);
    let part = |n: u64, w: &str| format!("{n} {w}{}", if n == 1 { "" } else { "s" });
    if d > 0 {
        format!("{}, {}", part(d, "day"), part(h, "hour"))
    } else if h > 0 {
        format!("{}, {m} min", part(h, "hour"))
    } else {
        format!("{m} min")
    }
}

fn gib(kib: u64) -> String {
    let g = kib as f64 / (1024.0 * 1024.0);
    if g >= 10.0 {
        format!("{g:.0} GiB")
    } else {
        format!("{g:.1} GiB")
    }
}

/// The rows the modules make from the facts, in the order asked for. A module whose
/// fact is not known makes none.
pub fn rows(info: &Info, modules: &[String], title: &str) -> Vec<Row> {
    let mut out = Vec::new();
    let title_text = if title.trim().is_empty() {
        format!("{}@{}", info.user, info.host)
    } else {
        title.to_string()
    };
    for module in modules {
        match module.as_str() {
            "title" => out.push(Row::Title(title_text.clone())),
            "separator" => out.push(Row::Separator),
            "blank" => out.push(Row::Blank),
            "colors" => out.push(Row::Colors),
            "emrac" => {
                let installed = info
                    .emrac
                    .clone()
                    .unwrap_or_else(|| info.binary_version.clone());
                out.push(item("emrac", installed, Role::Version));
            }
            "packages" => {
                if let Some(n) = info.packages {
                    let mut text = format!("{n} installed");
                    if let Some(b) = info.behind.filter(|b| *b > 0) {
                        text.push_str(&format!(", {b} behind"));
                    }
                    if let Some(o) = info.orphans.filter(|o| *o > 0) {
                        text.push_str(&format!(", {o} orphans"));
                    }
                    out.push(item("packages", text, Role::Package));
                }
            }
            "repos" if !info.repos.is_empty() => {
                out.push(item("repos", info.repos.join(", "), Role::Plain));
            }
            "libalpm" if !info.libalpm.is_empty() => {
                out.push(item("libalpm", info.libalpm.clone(), Role::Version));
            }
            "history" => {
                if let Some(n) = info.transactions {
                    out.push(item(
                        "history",
                        format!("{n} transaction{}", if n == 1 { "" } else { "s" }),
                        Role::Plain,
                    ));
                }
            }
            "upgrade" => {
                if let Some(d) = info.last_upgrade_days {
                    out.push(item(
                        "upgrade",
                        format!("last upgrade {}", crate::status::days_ago(d)),
                        Role::Plain,
                    ));
                }
            }
            "news" => {
                if let Some(n) = info.news_unread {
                    let (text, role) = if n == 0 {
                        ("all read".to_string(), Role::Ok)
                    } else {
                        (format!("{n} unread"), Role::Warn)
                    };
                    out.push(item("news", text, role));
                }
            }
            "holds" => {
                if let Some(n) = info.holds {
                    let (text, role) = if n == 0 {
                        ("none".to_string(), Role::Dim)
                    } else {
                        (format!("{n} held back"), Role::Warn)
                    };
                    out.push(item("holds", text, role));
                }
            }
            "sandbox" => {
                let (text, role) = match &info.sandbox {
                    Some(path) => (format!("bubblewrap ({path})"), Role::Ok),
                    None => ("bubblewrap not found".to_string(), Role::Warn),
                };
                out.push(item("sandbox", text, role));
            }
            "os" => {
                if let Some(v) = &info.os {
                    out.push(item("os", v.clone(), Role::Plain));
                }
            }
            "kernel" => {
                if let Some(v) = &info.kernel {
                    out.push(item("kernel", v.clone(), Role::Plain));
                }
            }
            "uptime" => {
                if let Some(s) = info.uptime_secs {
                    out.push(item("uptime", uptime_words(s), Role::Plain));
                }
            }
            "shell" => {
                if let Some(v) = &info.shell {
                    out.push(item("shell", v.clone(), Role::Plain));
                }
            }
            "terminal" => {
                if let Some(v) = &info.terminal {
                    out.push(item("terminal", v.clone(), Role::Plain));
                }
            }
            "cpu" => {
                if let Some(v) = &info.cpu {
                    let text = if info.cores > 0 {
                        format!("{v} ({} cores)", info.cores)
                    } else {
                        v.clone()
                    };
                    out.push(item("cpu", text, Role::Plain));
                }
            }
            "memory" => {
                if let Some((used, total)) = info.memory.filter(|(_, t)| *t > 0) {
                    out.push(item(
                        "memory",
                        format!(
                            "{} / {} ({}%)",
                            gib(used),
                            gib(total),
                            (used as f64 / total as f64 * 100.0).round() as u64
                        ),
                        Role::Plain,
                    ));
                }
            }
            "theme" if !info.theme.is_empty() => {
                out.push(item("theme", info.theme.clone(), Role::Accent));
            }
            "speed" => {
                out.push(item(
                    "speed",
                    format!("{} to get here", crate::perfmark::ms_text(info.speed_ms)),
                    Role::Ok,
                ));
            }
            _ => {}
        }
    }
    out
}

// ------------------------------------------------------------------ layout

/// The colours of the theme as blocks, two rows of them, as `emracfetch` does.
pub fn colour_blocks() -> [Vec<Role>; 2] {
    [
        vec![
            Role::Problem,
            Role::Warn,
            Role::Ok,
            Role::Note,
            Role::Brand,
            Role::Accent,
            Role::Version,
            Role::Path,
        ],
        vec![
            Role::Heat(0),
            Role::Heat(2),
            Role::Heat(4),
            Role::Heat(5),
            Role::Heat(6),
            Role::Heat(8),
            Role::Heat(10),
            Role::Dim,
        ],
    ]
}

/// The rows as lines: `key  value`, the keys aligned and in the brand colour.
pub fn row_lines(rows: &[Row], rule: &str, block: &str) -> Vec<Line> {
    let key_width = rows
        .iter()
        .filter_map(|r| match r {
            Row::Item { key, .. } => Some(key.chars().count()),
            _ => None,
        })
        .max()
        .unwrap_or(0);
    let mut out = Vec::new();
    for row in rows {
        match row {
            Row::Title(t) => out.push(vec![Seg::new(t.clone(), Role::Brand)]),
            Row::Separator => {
                let width = rows
                    .iter()
                    .filter_map(|r| match r {
                        Row::Title(t) => Some(t.chars().count()),
                        _ => None,
                    })
                    .max()
                    .unwrap_or(key_width);
                out.push(vec![Seg::new(rule.repeat(width.max(1)), Role::Dim)]);
            }
            Row::Blank => out.push(Vec::new()),
            Row::Item { key, value, role } => out.push(vec![
                Seg::new(format!("{key:<key_width$}", key = key), Role::Heading),
                Seg::new("  ".to_string(), Role::Plain),
                Seg::new(value.clone(), *role),
            ]),
            Row::Colors => {
                for roles in colour_blocks() {
                    out.push(
                        roles
                            .into_iter()
                            .map(|r| Seg::new(block.to_string(), r))
                            .collect(),
                    );
                }
            }
        }
    }
    out
}

/// The information is clipped to the room the logo leaves (a long CPU name does not
/// cost the logo), but not below this many columns: under it the logo is left out.
pub const MIN_INFO: usize = 40;

/// A line cut to `max` columns, with an ellipsis where it was cut.
pub fn clip(line: &Line, max: usize) -> Line {
    if line_width(line) <= max {
        return line.clone();
    }
    let mut out: Line = Vec::new();
    let mut used = 0;
    for seg in line {
        let room = max.saturating_sub(1).saturating_sub(used);
        let w = display_width(&seg.text);
        if w <= room {
            used += w;
            out.push(seg.clone());
        } else {
            let cut: String = seg.text.chars().take(room).collect();
            if !cut.is_empty() {
                out.push(Seg::new(cut, seg.role));
            }
            break;
        }
    }
    out.push(Seg::new("\u{2026}".to_string(), Role::Dim));
    out
}

/// Whether the logo and the rows fit side by side in `width`, the rows clipped if
/// they have to be (to no fewer than `MIN_INFO` columns).
pub fn fits(logo: &[Line], info: &[Line], gap: usize, width: usize) -> bool {
    let logo_width = logo.iter().map(line_width).max().unwrap_or(0);
    let info_width = info.iter().map(line_width).max().unwrap_or(0);
    !logo.is_empty() && logo_width + gap + info_width.min(MIN_INFO) <= width
}

/// The logo to draw: the one asked for, or a smaller one when that does not fit
/// (full, then small, then none), so a window of 80 columns still has a logo.
pub fn choose_logo(asked: Logo, color: &str, info: &[Line], gap: usize, width: usize) -> Vec<Line> {
    let order: &[Logo] = match asked {
        Logo::Full => &[Logo::Full, Logo::Small],
        Logo::Small => &[Logo::Small],
        Logo::None => &[],
    };
    order
        .iter()
        .map(|l| logo_lines(*l, color))
        .find(|lines| fits(lines, info, gap, width))
        .unwrap_or_default()
}

/// The logo and the rows side by side: the logo on the left, `gap` columns
/// between, both from the top. Rows too long for the room are clipped; when even
/// that leaves them too little the logo is left out and the rows are alone, so a
/// narrow window is never wrapped.
pub fn compose(logo: &[Line], info: &[Line], gap: usize, width: usize) -> Vec<Line> {
    let logo_width = logo.iter().map(line_width).max().unwrap_or(0);
    if !fits(logo, info, gap, width) {
        return info.iter().map(|l| clip(l, width)).collect();
    }
    let room = width - logo_width - gap;
    let info: Vec<Line> = info.iter().map(|l| clip(l, room)).collect();
    let info = &info[..];
    let rows = logo.len().max(info.len());
    (0..rows)
        .map(|i| {
            let mut line: Line = Vec::new();
            let left = logo.get(i).cloned().unwrap_or_default();
            let used = line_width(&left);
            line.extend(left);
            if let Some(right) = info.get(i).filter(|r| !r.is_empty()) {
                line.push(Seg::plain(" ".repeat(logo_width - used + gap)));
                line.extend(right.iter().cloned());
            }
            line
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::line_text;

    fn info() -> Info {
        Info {
            user: "pardhu".into(),
            host: "arch".into(),
            emrac: Some("0.3.0-66".into()),
            binary_version: "0.3.0".into(),
            packages: Some(1043),
            behind: Some(3),
            orphans: Some(2),
            repos: vec!["core".into(), "extra".into()],
            libalpm: "16.0.1".into(),
            transactions: Some(70),
            last_upgrade_days: Some(2),
            news_unread: Some(0),
            holds: Some(13),
            sandbox: Some("/usr/bin/bwrap".into()),
            os: Some("Arch Linux".into()),
            kernel: Some("7.3.7-zen1-1-zen".into()),
            uptime_secs: Some(3 * 86_400 + 4 * 3600),
            shell: Some("zsh".into()),
            terminal: Some("kitty".into()),
            cpu: Some("AMD Ryzen".into()),
            cores: 24,
            memory: Some((8 * 1024 * 1024, 32 * 1024 * 1024)),
            theme: "default \u{b7} unicode".into(),
            speed_ms: 3.2,
        }
    }

    fn mods(list: &str) -> Vec<String> {
        parse_modules(list).unwrap()
    }

    #[test]
    fn the_modules_are_checked_and_the_default_is_all_of_them_in_order() {
        assert!(parse_modules("title,emrac").is_ok());
        let err = parse_modules("title,nosuch").unwrap_err();
        assert!(
            err.contains("`nosuch` is not a module") && err.contains("packages"),
            "{err}"
        );
        let all = parse_modules("").unwrap();
        for (name, _) in MODULES {
            assert!(
                all.iter().any(|m| m == name),
                "{name} is not in the default"
            );
        }
        assert_eq!(all[0], "title");
    }

    #[test]
    fn each_module_makes_its_row_from_the_facts() {
        let rs = rows(
            &info(),
            &mods("title,emrac,packages,uptime,memory,news,holds,speed"),
            "",
        );
        assert_eq!(rs[0], Row::Title("pardhu@arch".into()));
        let text: Vec<String> = row_lines(&rs, "-", "#").iter().map(line_text).collect();
        assert!(text
            .iter()
            .any(|l| l.contains("emrac") && l.contains("0.3.0-66")));
        assert!(text
            .iter()
            .any(|l| l.contains("1043 installed, 3 behind, 2 orphans")));
        assert!(text.iter().any(|l| l.contains("3 days, 4 hours")));
        assert!(text.iter().any(|l| l.contains("8.0 GiB / 32 GiB (25%)")));
        assert!(text.iter().any(|l| l.contains("all read")));
        assert!(text.iter().any(|l| l.contains("13 held back")));
        assert!(text.iter().any(|l| l.contains("3.2 ms to get here")));
    }

    #[test]
    fn a_fact_that_is_not_known_leaves_its_line_out() {
        let mut i = info();
        i.packages = None;
        i.os = None;
        i.memory = None;
        i.repos.clear();
        let rs = rows(&i, &mods("packages,os,memory,repos,kernel"), "");
        assert_eq!(rs.len(), 1, "{rs:?}");
        // a sandbox that is missing is said, not hidden
        i.sandbox = None;
        let rs = rows(&i, &mods("sandbox"), "");
        assert!(matches!(&rs[0], Row::Item { value, .. } if value.contains("not found")));
    }

    #[test]
    fn the_title_can_be_set_and_the_order_is_the_orders() {
        let rs = rows(&info(), &mods("kernel,title"), "emrac forever");
        assert!(matches!(&rs[0], Row::Item { key, .. } if key == "kernel"));
        assert_eq!(rs[1], Row::Title("emrac forever".into()));
    }

    #[test]
    fn keys_line_up_and_the_rule_is_as_long_as_the_title() {
        let rs = rows(&info(), &mods("title,separator,emrac,packages"), "");
        let lines: Vec<String> = row_lines(&rs, "-", "#").iter().map(line_text).collect();
        assert_eq!(lines[1], "-".repeat("pardhu@arch".len()));
        assert!(lines[2].starts_with("emrac     "), "{:?}", lines[2]);
        assert!(lines[3].starts_with("packages  "), "{:?}", lines[3]);
    }

    #[test]
    fn the_colours_are_two_rows_of_blocks() {
        let lines = row_lines(&[Row::Colors], "-", "#");
        assert_eq!(lines.len(), 2);
        assert_eq!(line_text(&lines[0]), "########");
    }

    #[test]
    fn the_logo_sits_left_of_the_rows_from_the_top() {
        let logo = logo_lines(Logo::Small, "gradient");
        let info_lines: Vec<Line> = (0..6)
            .map(|i| vec![Seg::plain(format!("row {i}"))])
            .collect();
        let out = compose(&logo, &info_lines, 3, 100);
        assert_eq!(out.len(), 6, "as many lines as the longer of the two");
        let first = line_text(&out[0]);
        assert!(
            first.starts_with(LOGO_SMALL[0]) && first.ends_with("row 0"),
            "{first:?}"
        );
        // the rows under the logo line up with the first
        let col = |l: &str| l.find("row ").unwrap();
        assert_eq!(col(&line_text(&out[0])), col(&line_text(&out[5])));
        let last_logo = line_text(&out[3]);
        assert!(last_logo.starts_with(LOGO_SMALL[3]) && last_logo.ends_with("row 3"));
    }

    #[test]
    fn a_narrow_window_gets_the_rows_without_the_logo() {
        let logo = logo_lines(Logo::Full, "gradient");
        let info_lines = vec![vec![Seg::plain("x".repeat(40))]];
        assert_eq!(compose(&logo, &info_lines, 3, 60), info_lines);
        assert_eq!(compose(&[], &info_lines, 3, 200), info_lines);
        assert_eq!(compose(&logo, &info_lines, 3, 200).len(), logo.len());
    }

    #[test]
    fn a_long_value_is_clipped_and_does_not_cost_the_logo() {
        // what a CI machine's CPU name did: 51 columns beside a 28-column logo in 80
        let logo = logo_lines(Logo::Small, "gradient");
        let long = vec![
            Seg::plain("cpu       "),
            Seg::plain("AMD EPYC 9V45 96-Core Processor (4 cores)"),
        ];
        assert_eq!(line_width(&long), 51);
        let out = compose(&logo, std::slice::from_ref(&long), 3, 80);
        let first = line_text(&out[0]);
        assert!(
            first.starts_with(LOGO_SMALL[0]),
            "the logo stays: {first:?}"
        );
        assert!(
            first.ends_with('\u{2026}'),
            "the value is clipped: {first:?}"
        );
        assert!(line_width(&out[0]) <= 80, "{}", line_width(&out[0]));
        // with no logo the rows are clipped to the window as well
        let alone = compose(&[], &[long], 3, 30);
        assert!(line_width(&alone[0]) <= 30 && line_text(&alone[0]).ends_with('\u{2026}'));
    }

    #[test]
    fn clipping_keeps_short_lines_and_marks_the_cut() {
        let short = vec![Seg::plain("abc")];
        assert_eq!(clip(&short, 10), short);
        let cut = clip(&vec![Seg::plain("abcdefghij")], 6);
        assert_eq!(line_text(&cut), "abcde\u{2026}");
        // the cut can fall in a later segment
        let two = vec![Seg::plain("key  "), Seg::plain("value-is-long")];
        assert_eq!(line_text(&clip(&two, 9)), "key  val\u{2026}");
    }

    #[test]
    fn a_logo_that_does_not_fit_gives_way_to_a_smaller_one() {
        let rows = vec![vec![Seg::plain("x".repeat(40))]];
        // wide: the full logo (41 columns + 3 + 40)
        let wide = choose_logo(Logo::Full, "gradient", &rows, 3, 100);
        assert_eq!(wide.len(), 5);
        // 80 columns: the small one (28 + 3 + 40)
        let narrow = choose_logo(Logo::Full, "gradient", &rows, 3, 80);
        assert_eq!(narrow.len(), 4);
        // 50 columns: none
        assert!(choose_logo(Logo::Full, "gradient", &rows, 3, 50).is_empty());
        // asked for small: never the full one, and none when it does not fit
        assert_eq!(choose_logo(Logo::Small, "gradient", &rows, 3, 200).len(), 4);
        assert!(choose_logo(Logo::None, "gradient", &rows, 3, 200).is_empty());
    }

    #[test]
    fn the_logo_colour_is_a_gradient_or_a_role() {
        let g = logo_lines(Logo::Full, "gradient");
        assert_eq!(g[0][0].role, Role::Brand);
        assert_eq!(g[4][0].role, Role::Accent);
        let one = logo_lines(Logo::Full, "ok");
        assert!(one.iter().all(|l| l[0].role == Role::Ok));
        assert!(check_logo_color("gradient") && check_logo_color("warn"));
        assert!(!check_logo_color("purple"));
        assert!(logo_lines(Logo::None, "gradient").is_empty());
    }

    #[test]
    fn the_logos_are_ascii_and_every_row_is_as_wide_as_the_others() {
        for rows in [&LOGO_FULL[..], &LOGO_SMALL[..]] {
            assert!(rows.iter().all(|r| r.is_ascii()));
            let w = rows[0].chars().count();
            assert!(rows.iter().all(|r| r.chars().count() == w), "{rows:?}");
        }
        assert_eq!(Logo::parse("small"), Some(Logo::Small));
        assert_eq!(Logo::parse("big"), None);
    }

    #[test]
    fn uptime_is_in_words() {
        assert_eq!(uptime_words(90), "1 min");
        assert_eq!(uptime_words(3600 + 5 * 60), "1 hour, 5 min");
        assert_eq!(uptime_words(2 * 86_400 + 3600), "2 days, 1 hour");
    }
}
