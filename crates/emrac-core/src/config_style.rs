//! The look of `config.toml`: a banner, a framed header per section, and for
//! every key what it does, its default and what it accepts, with a flag on
//! the ones that differ from the default. The file is written from the values
//! in a `Config`, so `config set` and `config unset` keep it in this shape;
//! comments are not parsed back, only regenerated.

use crate::config::Config;

const WIDTH: usize = 72;

/// "EMRAC" in plain ASCII, five rows.
const LOGO: [&str; 5] = [
    r" _____   __  __   ____       _       ____ ",
    r"| ____| |  \/  | |  _ \     / \     / ___|",
    r"|  _|   | |\/| | | |_) |   / _ \   | |    ",
    r"| |___  | |  | | |  _ <   / ___ \  | |___ ",
    r"|_____| |_|  |_| |_| \_\ /_/   \_\  \____|",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Bool,
    Number,
    Text,
    /// A number that may be absent (TOML has no null: it is left commented out).
    OptNumber,
}

struct Key {
    name: &'static str,
    kind: Kind,
    /// One line: what it does.
    does: &'static str,
    /// What it accepts.
    accepts: &'static str,
    /// An example for an optional key that is currently unset.
    example: &'static str,
}

struct Section {
    name: &'static str,
    icon: &'static str,
    blurb: &'static str,
    keys: &'static [Key],
}

/// What a key takes, in the words the config file uses (`"full" | "small" | "none"`),
/// for the error that says a value is not one of them.
pub fn accepts_of(key: &str) -> Option<&'static str> {
    let (section, name) = key.split_once('.')?;
    SECTIONS
        .iter()
        .find(|s| s.name == section)?
        .keys
        .iter()
        .find(|k| k.name == name)
        .map(|k| k.accepts)
}

const fn key(name: &'static str, kind: Kind, does: &'static str, accepts: &'static str) -> Key {
    Key {
        name,
        kind,
        does,
        accepts,
        example: "",
    }
}

const BOOL: &str = "true | false";
const NUM: &str = "a whole number; 0 turns the limit off";

const SECTIONS: &[Section] = &[
    Section {
        name: "flags",
        icon: "⚑",
        blurb: "defaults for the global command-line switches",
        keys: &[
            key("offline", Kind::Bool, "never touch the network; the AUR is skipped", BOOL),
            key("yes", Kind::Bool, "answer yes to every confirmation (pacman gets --noconfirm); silence is never consent, so leave it off unless you script emrac", BOOL),
            key("dry_run", Kind::Bool, "show what would happen and change nothing, on every command", BOOL),
            key("json", Kind::Bool, "print machine-readable JSON instead of text", BOOL),
            key("quiet", Kind::Bool, "print only errors", BOOL),
        ],
    },
    Section {
        name: "review",
        icon: "◉",
        blurb: "what you are shown before an AUR package is built",
        keys: &[
            key("skip_pkgbuild", Kind::Bool, "do not show the PKGBUILD for review (the audit still runs)", BOOL),
            key("skip_diff", Kind::Bool, "do not show the diff of an AUR package that changed since you last built it", BOOL),
            key("inspect_official", Kind::Bool, "download official packages first and show what they would change before installing", BOOL),
        ],
    },
    Section {
        name: "search",
        icon: "⌕",
        blurb: "how `emrac search` behaves",
        keys: &[
            Key {
                name: "limit",
                kind: Kind::OptNumber,
                does: "show at most this many results; leave it out for no limit",
                accepts: "a whole number, or unset",
                example: "20",
            },
            key("official", Kind::Bool, "search only the official repositories", BOOL),
            key("aur", Kind::Bool, "search only the AUR", BOOL),
        ],
    },
    Section {
        name: "snapshot",
        icon: "❄",
        blurb: "restore points of the installed package set",
        keys: &[key(
            "before_upgrade",
            Kind::Bool,
            "save a restore point right before `emrac upgrade` changes anything (see `emrac snapshot list`)",
            BOOL,
        )],
    },
    Section {
        name: "build",
        icon: "⚒",
        blurb: "limits on sandboxed AUR builds; 0 turns a limit off",
        keys: &[
            key("timeout_minutes", Kind::Number, "stop a build after this many minutes", NUM),
            key("memory_percent", Kind::Number, "memory ceiling as a percentage of total RAM; swap is not allowed", "0 to 100; 0 turns the limit off"),
            key("max_tasks", Kind::Number, "most processes and threads a build may have", NUM),
            key("tmpfs_gib", Kind::Number, "size cap of the build's /tmp and $HOME, in GiB", NUM),
            key("remove_make_deps", Kind::Text, "what to do with the packages an AUR build installed only to build (compilers, cmake, ...) once nothing needs them: ask lists them and asks, always removes them, never leaves them", "\"ask\" | \"always\" | \"never\""),
        ],
    },
    Section {
        name: "cache",
        icon: "⛁",
        blurb: "what `emrac cache clean` keeps",
        keys: &[
            key("policy", Kind::Text, "standard keeps the installed and the previous version of every package; lean keeps only what undoing recent changes needs and what cannot be downloaded again", "\"standard\" | \"lean\""),
            key("keep_days", Kind::Number, "with lean: everything done in the last this-many days stays undoable", "a whole number of days"),
        ],
    },
    Section {
        name: "score",
        icon: "✓",
        blurb: "how much each part of `emrac score` counts overall",
        keys: &[
            key("performance", Kind::Number, "weight of Performance in the overall number: 0 leaves it out, 10 is the most; the default is 1, and 0 for the proxy dimensions", "0 to 10"),
            key("build_time", Kind::Number, "weight of Build time", "0 to 10"),
            key("maintenance", Kind::Number, "weight of Maintenance", "0 to 10"),
            key("security", Kind::Number, "weight of Security", "0 to 10"),
            key("reproducibility", Kind::Number, "weight of Reproducibility (what the Arch rebuilders found for this version)", "0 to 10"),
            key("provenance", Kind::Number, "weight of Provenance (where the package comes from and how it is signed)", "0 to 10"),
            key("compatibility", Kind::Number, "weight of Compatibility (architecture, dependencies, conflicts)", "0 to 10"),
            key("packaging", Kind::Number, "weight of Packaging quality, a proxy from the packaging history; 0 by default", "0 to 10"),
            key("upstream", Kind::Number, "weight of Upstream health (OpenSSF Scorecard, OSV), a proxy; 0 by default", "0 to 10"),
            key("popularity", Kind::Number, "weight of Popularity, a proxy; 0 by default", "0 to 10"),
            key("source", Kind::Number, "weight of Source worthiness", "0 to 10"),
        ],
    },
    Section {
        name: "clui",
        icon: "✦",
        blurb: "how emrac looks and moves",
        keys: &[
            key("animations", Kind::Text, "regular: nothing moves, as before; active: a spinner or a progress bar while emrac itself is waiting (never over pacman's or a build's own output, never when piped, in CI or with --json)", "\"regular\" | \"active\""),
            key("color", Kind::Text, "auto: colours on a terminal unless NO_COLOR is set; always; never. The --color flag overrides it", "\"auto\" | \"always\" | \"never\""),
            key("unicode", Kind::Text, "auto: Unicode marks, lines and bars when the locale is UTF-8, ASCII otherwise; always; never", "\"auto\" | \"always\" | \"never\""),
            key("theme", Kind::Text, "the colours: default, light (for a light background), mono (bold and dim only) or high-contrast", "\"default\" | \"light\" | \"mono\" | \"high-contrast\""),
            key("pacman", Kind::Text, "emrac: on a terminal, pacman's transaction (downloads, checks, installs, hooks) is shown in emrac's style while pacman does the work; its questions, warnings and errors are untouched. native: pacman's own output", "\"emrac\" | \"native\""),
            key("timing", Kind::Text, "auto: on a terminal, a last line says how long emrac itself took, the CPU it used and its peak memory (the time pacman, builds, downloads and your answers took is left out and said as \"waited\"); always (unless --json or --quiet); never", "\"auto\" | \"always\" | \"never\""),
            key("builds", Kind::Text, "emrac: on a terminal, an AUR build is shown in emrac's style: the phases of makepkg with a clock, the compiler's lines folded into one live line (a bar when the build says how far it is, what it is compiling), warnings counted, errors shown at once, the whole output kept in a log. native: makepkg's own output", "\"emrac\" | \"native\""),
        ],
    },
    Section {
        name: "advisor",
        icon: "✎",
        blurb: "advice under a big plan; it blocks nothing",
        keys: &[
            key("enabled", Kind::Bool, "say something under a plan whose download, disk growth or number of new packages is large", BOOL),
            key("large_download_mib", Kind::Number, "advise when a plan downloads at least this many MiB; 0 turns this one off", NUM),
            key("large_growth_mib", Kind::Number, "advise when a plan needs at least this many MiB more disk; 0 turns this one off", NUM),
            key("many_dependencies", Kind::Number, "advise when at least this many packages come along that you did not ask for; 0 turns this one off", NUM),
        ],
    },
    Section {
        name: "install",
        icon: "⇩",
        blurb: "what `emrac install` does with the packages you name",
        keys: &[
            key("prefer", Kind::Text, "repository: an official package is the repository's binary; recommend: it is built from Arch's packaging source here where `emrac recommend` says source with some confidence (medium or high). `--source` and `--binary` on the command line win", "\"repository\" | \"recommend\""),
        ],
    },
    Section {
        name: "bisect",
        icon: "\u{2442}",
        blurb: "what `emrac bisect` may change on this machine",
        keys: &[
            key("mode", Kind::Text, "protected: bisect visits earlier states by changing ordinary packages only; the kernel, glibc, systemd, pacman, the shell and base tools, the boot and storage tools are never changed on a live host, and a state that needs one is not visited. analysis: it never changes anything. (isolated, which would test those in a disposable VM, is planned and not built.) There is no setting that lifts the protection", "\"protected\" | \"analysis\""),
            key("protected_extra", Kind::Text, "package names, separated by commas, that bisect also never changes; this only ever adds to the built-in protected list", "e.g. \"nvidia,nvidia-utils\""),
        ],
    },
    Section {
        name: "perf",
        icon: "\u{23f1}",
        blurb: "where `emrac perfmark --save` keeps what it measured",
        keys: &[key(
            "dir",
            Kind::Text,
            "the directory for saved benchmarks; empty: emrac-perf/ in emrac's own directory, ~/.local/share/emrac/emrac-perf/. `~/` stands for your home directory",
            "\"/path\" | \"~/path\" | \"\"",
        )],
    },
    Section {
        name: "emracf",
        icon: "\u{2728}",
        blurb: "what `emrac emracfetch` shows, and how",
        keys: &[
            key("logo", Kind::Text, "full: the five-row logo; small: four rows; none: only the information", "\"full\" (or \"default\") | \"small\" | \"none\""),
            key("modules", Kind::Text, "what is shown and in what order, separated by commas; empty: all of them. title, separator, emrac, packages, repos, libalpm, history, upgrade, news, holds, sandbox, os, kernel, uptime, shell, terminal, cpu, memory, theme, speed, blank, colors", "e.g. \"title,separator,emrac,packages,speed,colors\""),
            key("gap", Kind::Number, "columns between the logo and the information, 1 to 8", "1 to 8"),
            key("title", Kind::Text, "the title line; empty: user@host", "e.g. \"emrac\""),
            key("logo_color", Kind::Text, "gradient: from the theme's brand colour to its accent down the logo; or one colour of the theme for all of it: brand, accent, ok, warn, problem, note, package, version, command, path, heading", "\"gradient\" (or \"default\") | a colour of the theme"),
        ],
    },
    Section {
        name: "safety",
        icon: "⛨",
        blurb: "the checks made before a transaction changes anything",
        keys: &[
            key(
                "preflight",
                Kind::Text,
                "block stops a transaction that would run out of space, leave no way to boot, or run the battery flat; warn shows the problem and goes on; off skips the checks",
                "\"block\" | \"warn\" | \"off\"",
            ),
            key(
                "partial_upgrade",
                Kind::Text,
                "what to do when installing or upgrading only some packages would leave other upgrades waiting, a partial upgrade that Arch does not support; --allow-partial lets one run through",
                "\"refuse\" | \"warn\" | \"off\"",
            ),
            key(
                "arch_news",
                Kind::Text,
                "the Arch news before an upgrade: gate warns about unread news and stops for a critical item (a breaking change, manual intervention, or a change touching the kernel, bootloader, C library, systemd, pacman, drivers); warn never stops; off does not look",
                "\"gate\" | \"warn\" | \"off\"",
            ),
            key(
                "vulnerabilities",
                Kind::Text,
                "what to do when a plan would install a version that has a confirmed open High or Critical entry in the Arch Security Tracker (an entry that looks stale, or that you ignored, never counts): warn shows it, block stops, off does not look",
                "\"warn\" | \"block\" | \"off\"",
            ),
            key(
                "signatures",
                Kind::Text,
                "what to do when pacman's SigLevel is weakened (Never, TrustAll or Optional) for a repository and the run takes pacman's default answers (--yes): block stops it, warn only says so, off does not look. An interactive run only ever warns",
                "\"block\" | \"warn\" | \"off\"",
            ),
            key(
                "db_backup",
                Kind::Text,
                "on keeps a small backup of pacman's local package database before each transaction (the newest 3, in ~/.local/share/emrac/pacman-db) and checks it before and after with pacman -Dk; off does neither",
                "\"on\" | \"off\"",
            ),
        ],
    },
    Section {
        name: "self",
        icon: "↻",
        blurb: "how emrac learns about its own releases (`emrac self`)",
        keys: &[
            key("source", Kind::Text, "where the release index and news come from", "an https:// address or a file:// path"),
            key("channel", Kind::Text, "which releases `emrac self upgrade` offers; prerelease also sees the stable ones, rolling also the signed build that follows each update", "\"stable\" | \"prerelease\" | \"rolling\""),
            key("require_signature", Kind::Bool, "refuse a release index without a valid gpg signature by signing_key", BOOL),
            key("signing_key", Kind::Text, "fingerprint of the gpg key that signs the release index (empty: emrac's own release key)", "a 16 to 64 digit hex fingerprint, or empty"),
            key("allow_unsigned", Kind::Bool, "accept an unsigned release index and rules feed although emrac has a release key built in", BOOL),
        ],
    },
];

fn pad(text: &str, width: usize) -> String {
    let n = text.chars().count();
    format!("{text}{}", " ".repeat(width.saturating_sub(n)))
}

fn rule(left: char, fill: char, right: char) -> String {
    format!("# {left}{}{right}", fill.to_string().repeat(WIDTH - 2))
}

fn line(left: char, inner: &str, right: char) -> String {
    format!("# {left}{}{right}", pad(inner, WIDTH - 2))
}

/// `a` on the left, `b` flush right, inside a frame.
fn spread(left: char, a: &str, b: &str, right: char) -> String {
    let room = WIDTH - 2;
    let gap = room.saturating_sub(a.chars().count() + b.chars().count());
    line(left, &format!("{a}{}{b}", " ".repeat(gap)), right)
}

/// `text` wrapped at `width` columns after `first` on the first line and
/// `rest` on the others.
fn wrap(first: &str, rest: &str, text: &str, width: usize) -> String {
    let mut out = String::new();
    let mut current = first.to_string();
    let mut fresh = true;
    for word in text.split_whitespace() {
        if !fresh && current.chars().count() + 1 + word.chars().count() > width {
            out.push_str(&current);
            out.push('\n');
            current = rest.to_string();
            fresh = true;
        }
        if !fresh {
            current.push(' ');
        }
        current.push_str(word);
        fresh = false;
    }
    out.push_str(&current);
    out.push('\n');
    out
}

fn toml_value(kind: Kind, raw: &str) -> String {
    match kind {
        Kind::Bool | Kind::Number | Kind::OptNumber => raw.to_string(),
        Kind::Text => toml::Value::String(raw.to_string()).to_string(),
    }
}

/// The whole file for `config`.
pub fn render(config: &Config) -> String {
    let defaults = Config::default();
    let mut out = String::new();

    out.push_str(&rule('╔', '═', '╗'));
    out.push('\n');
    out.push_str(&line('║', "", '║'));
    out.push('\n');
    for row in LOGO {
        out.push_str(&line('║', &format!("   {row}"), '║'));
        out.push('\n');
    }
    out.push_str(&line('║', "", '║'));
    out.push('\n');
    out.push_str(&line(
        '║',
        "   configuration  ·  an auditable package manager for Arch Linux",
        '║',
    ));
    out.push('\n');
    out.push_str(&line('║', "", '║'));
    out.push('\n');
    out.push_str(&spread('║', "", "« Sic Mundus Creatus Est »   ", '║'));
    out.push('\n');
    out.push_str(&rule('╚', '═', '╝'));
    out.push_str(
        "\n#\n\
#   Change a value     emrac config set <key> <value>   e.g. build.memory_percent 50\n\
#   Back to default    emrac config unset <key>\n\
#   Read this file     emrac config show     Check it   emrac config validate\n\
#   Edit by hand       emrac config edit\n\
#\n\
#   ✦ Each value says what it does, its default, and what it accepts.\n\
#   ✦ A value that differs from its default is flagged at the end of its line.\n\
#   ✦ emrac rewrites this file when you use `config set` or `config unset`:\n\
#     your values are kept, the comments are regenerated. Keep notes elsewhere.\n\n",
    );

    for section in SECTIONS {
        out.push_str(&rule('┏', '━', '┓'));
        out.push('\n');
        out.push_str(&spread(
            '┃',
            &format!(" {}  {}", section.icon, section.name),
            &format!("{} ", section.blurb),
            '┃',
        ));
        out.push('\n');
        out.push_str(&rule('┗', '━', '┛'));
        out.push_str(&format!("\n[{}]\n", section.name));

        for key in section.keys {
            let full = format!("{}.{}", section.name, key.name);
            let now = config.get(&full).unwrap_or_default();
            let default = defaults.get(&full).unwrap_or_default();
            let shown_default = if key.kind == Kind::Text && default.is_empty() {
                "(empty)".to_string()
            } else {
                default.clone()
            };
            out.push('\n');
            out.push_str(&wrap(
                &format!("# ▸ {} — ", key.name),
                "#     ",
                key.does,
                WIDTH + 2,
            ));
            let facts = format!("default: {shown_default}     accepts: {}", key.accepts);
            if facts.chars().count() <= 76 {
                out.push_str(&format!("#     {facts}\n"));
            } else {
                out.push_str(&format!(
                    "#     default: {shown_default}\n#     accepts: {}\n",
                    key.accepts
                ));
            }
            if key.kind == Kind::OptNumber && now == "unset" {
                out.push_str(&format!("# {} = {}\n", key.name, key.example));
                continue;
            }
            let value = toml_value(key.kind, &now);
            let assignment = format!("{} = {value}", key.name);
            if now == default {
                out.push_str(&assignment);
            } else {
                let width = (assignment.chars().count() + 2).max(36);
                out.push_str(&format!(
                    "{}# ◂ changed (default: {shown_default})",
                    pad(&assignment, width)
                ));
            }
            out.push('\n');
        }
        out.push('\n');
    }

    out.push_str(
        "# ─────────────────────────── end of configuration ───────────────────────────\n",
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reparsed(c: &Config) -> String {
        let back: Config = toml::from_str(&render(c)).expect("the styled file is valid TOML");
        toml::to_string_pretty(&back).unwrap()
    }

    fn plain(c: &Config) -> String {
        toml::to_string_pretty(c).unwrap()
    }

    #[test]
    fn the_default_file_reads_back_to_the_same_settings() {
        let c = Config::default();
        assert_eq!(reparsed(&c), plain(&c));
    }

    #[test]
    fn every_key_survives_a_change_including_awkward_text() {
        let mut c = Config::default();
        for (k, v) in [
            ("flags.offline", "true"),
            ("flags.yes", "true"),
            ("flags.dry_run", "true"),
            ("flags.json", "true"),
            ("flags.quiet", "true"),
            ("review.skip_pkgbuild", "true"),
            ("review.skip_diff", "true"),
            ("review.inspect_official", "true"),
            ("search.limit", "20"),
            ("search.official", "true"),
            ("search.aur", "true"),
            ("snapshot.before_upgrade", "true"),
            ("build.timeout_minutes", "30"),
            ("build.memory_percent", "50"),
            ("build.max_tasks", "100"),
            ("build.tmpfs_gib", "2"),
            ("build.remove_make_deps", "never"),
            ("cache.policy", "lean"),
            ("cache.keep_days", "3"),
            ("score.performance", "2"),
            ("score.build_time", "3"),
            ("score.maintenance", "4"),
            ("score.security", "5"),
            ("score.popularity", "2"),
            ("score.reproducibility", "4"),
            ("score.provenance", "5"),
            ("score.compatibility", "6"),
            ("score.packaging", "3"),
            ("score.upstream", "2"),
            ("score.source", "6"),
            ("clui.animations", "active"),
            ("clui.color", "never"),
            ("clui.unicode", "never"),
            ("clui.theme", "mono"),
            ("clui.pacman", "native"),
            ("clui.builds", "native"),
            ("clui.timing", "never"),
            ("install.prefer", "recommend"),
            ("bisect.mode", "analysis"),
            ("bisect.protected_extra", "a,b"),
            ("perf.dir", "~/perf runs/\"x\""),
            ("emracf.logo", "small"),
            ("emracf.modules", "title,emrac,colors"),
            ("emracf.gap", "5"),
            ("emracf.title", "my \"emrac\""),
            ("emracf.logo_color", "warn"),
            ("advisor.enabled", "false"),
            ("advisor.large_download_mib", "5"),
            ("advisor.large_growth_mib", "6"),
            ("advisor.many_dependencies", "7"),
            ("safety.preflight", "warn"),
            ("safety.partial_upgrade", "off"),
            ("safety.arch_news", "warn"),
            ("safety.db_backup", "off"),
            ("safety.vulnerabilities", "block"),
            ("safety.signatures", "warn"),
            ("self.source", "file:///tmp/a \"b\"\\c/releases.json"),
            ("self.channel", "prerelease"),
            ("self.require_signature", "true"),
            ("self.signing_key", "ABCDEF0123456789ABCDEF"),
        ] {
            c.set(k, v).unwrap();
        }
        assert_eq!(reparsed(&c), plain(&c));
        let text = render(&c);
        assert_eq!(text.matches("◂ changed").count(), 60, "{text}");
    }

    #[test]
    fn the_banner_spells_emrac_in_plain_ascii_inside_the_box() {
        let text = render(&Config::default());
        for row in LOGO {
            assert!(row.is_ascii(), "{row:?}");
            assert!(
                row.chars().count() <= WIDTH - 2 - 3,
                "fits the box: {row:?}"
            );
            assert!(
                text.lines()
                    .any(|l| l.starts_with("# ║   ") && l.contains(row.trim_end())),
                "{row:?} is in the box"
            );
        }
        let widths: std::collections::HashSet<usize> =
            LOGO.iter().map(|r| r.chars().count()).collect();
        assert_eq!(widths.len(), 1, "every row of the logo is the same width");
    }

    #[test]
    fn rewriting_a_rendered_file_changes_nothing() {
        let mut c = Config::default();
        c.set("cache.policy", "lean").unwrap();
        let first = render(&c);
        let again: Config = toml::from_str(&first).unwrap();
        assert_eq!(render(&again), first);
    }

    #[test]
    fn an_unset_limit_is_shown_commented_and_a_set_one_is_a_value() {
        let mut c = Config::default();
        let text = render(&c);
        assert!(text.contains("\n# limit = 20\n"), "{text}");
        assert!(!text.contains("\nlimit ="));
        c.set("search.limit", "5").unwrap();
        let text = render(&c);
        assert!(text.contains("\nlimit = 5 "), "{text}");
        assert!(text.contains("◂ changed"));
    }

    #[test]
    fn the_file_is_framed_documented_and_not_wider_than_it_should_be() {
        let text = render(&Config::default());
        assert!(text.starts_with("# ╔"));
        assert!(text.contains("configuration  ·  an auditable package manager"));
        assert!(text.contains("Sic Mundus Creatus Est"));
        for s in [
            "[flags]",
            "[review]",
            "[search]",
            "[snapshot]",
            "[build]",
            "[cache]",
            "[score]",
            "[clui]",
            "[advisor]",
            "[install]",
            "[safety]",
            "[self]",
        ] {
            assert!(text.contains(&format!("\n{s}\n")), "{s}");
        }
        assert!(text.contains("# ▸ memory_percent — memory ceiling"));
        assert!(
            text.lines()
                .filter(|l| l.starts_with('#'))
                .all(|l| l.chars().count() <= 90),
            "no comment line runs on"
        );
        assert!(text.contains("# ▸ yes — answer yes to every confirmation"));
        assert!(text.contains("default: 75"));
        assert!(
            text.contains("default: (empty)"),
            "an empty default is said"
        );
        for l in text.lines().filter(|l| {
            l.starts_with("# ╔")
                || l.starts_with("# ┏")
                || l.starts_with("# ║")
                || l.starts_with("# ┃")
        }) {
            assert_eq!(l.chars().count(), WIDTH + 2, "{l:?}");
        }
        assert!(
            !text.contains("◂ changed"),
            "a default config flags nothing"
        );
    }
}
