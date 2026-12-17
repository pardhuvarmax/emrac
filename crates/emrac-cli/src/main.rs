mod cli;
mod commands;
mod didyoumean;
mod output;
mod prompt;
mod review_view;
mod view;

use emrac_core::{Config, Limits, Result, Sources};

use cli::{
    BundleCommand, CapsuleCommand, Cli, Commands, HistoryCommand, LedgerCommand, MirrorsCommand,
    NewsCommand, SelfCommand, SnapshotCommand, WatchCommand,
};
use commands::aur_install::BuildChoice;
use commands::rollback::Which;

fn main() {
    emrac_core::latency::begin();
    // Rust ignores SIGPIPE by default, which turns `emrac … | head` into a
    // panic inside `println!`. Restore the default so the process just ends,
    // like any other Unix tool.
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }

    warn_if_root();

    // `emrac --version` on a terminal shows the banner; piped it stays the plain
    // text clap prints, which scripts may read.
    if matches!(std::env::args().nth(1).as_deref(), Some("--version" | "-V")) {
        let st = emrac_core::style::Style::stdout();
        if st.fancy {
            print!(
                "{}",
                view::version_banner(
                    &st,
                    env!("CARGO_PKG_VERSION"),
                    emrac_core::libalpm_version(),
                    env!("CARGO_PKG_AUTHORS"),
                    env!("CARGO_PKG_HOMEPAGE"),
                )
            );
            early_timing(true, false);
            return;
        }
    }

    let (cli, name) = {
        use clap::FromArgMatches;
        // clap ends the run itself for `--help`, `--version` and a usage error; the
        // timing line is still said for those
        let matches = match cli::command_styled(&early_style()).try_get_matches() {
            Ok(matches) => matches,
            Err(e) => {
                use clap::error::ErrorKind;
                let code = e.exit_code();
                // a mistyped command may be offered back, corrected (it ends the run itself on a yes)
                if e.kind() == clap::error::ErrorKind::InvalidSubcommand {
                    didyoumean::offer_command(&e);
                }
                let _ = e.print();
                // a help page shown, even for a bare `emrac` (exit status 2), is not a failure
                let helped = matches!(
                    e.kind(),
                    ErrorKind::DisplayHelp
                        | ErrorKind::DisplayVersion
                        | ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand
                );
                early_timing(code == 0 || helped, helped);
                std::process::exit(code);
            }
        };
        let name = matches.subcommand_name().unwrap_or("emrac").to_string();
        (
            Cli::from_arg_matches(&matches).unwrap_or_else(|e| e.exit()),
            name,
        )
    };

    init_style(&cli);
    // `emrac perfmark` runs emrac with `EMRAC_TIMING_FILE`: the figures go to the
    // file, not to the terminal
    let timing = timing_file().is_some() || timing_wanted(&cli);
    if timing {
        emrac_core::latency::start_sampler();
    }

    let mut failed = false;
    match run(&cli) {
        Ok(()) => {
            commands::oops::succeeded();
            // The transaction was committed (and recorded as such), but a hook that
            // runs after it failed: the run is not a success.
            let hooks = emrac_core::hook_watch::take();
            if !hooks.is_empty() {
                emrac_core::say_err!(
                    emrac_core::Voice::Warns,
                    "the transaction was committed, but {} failed after it: {}. The packages are installed; what the hook was to do was not done. Look at pacman's output above, and run it again by hand once its cause is fixed.",
                    if hooks.len() == 1 { "a post-transaction hook" } else { "post-transaction hooks" },
                    hooks.join(", ")
                );
                failed = true;
            }
        }
        // the person said no at pacman's own question: a choice, not a failure
        Err(emrac_core::Error::PacmanDeclined) => {
            emrac_core::say!(
                emrac_core::Voice::Notes,
                "okay, nothing was changed: you answered no to pacman's question."
            );
        }
        Err(err) => {
            emrac_core::say_err!(err.voice(), "{err}");
            // a mistyped package name may be offered back, corrected (it ends the run itself on a yes)
            commands::oops::remember(&name, &err);
            didyoumean::offer_package(&err);
            failed = true;
        }
    }
    if timing {
        print_timing(&name, !failed);
    }
    if failed {
        std::process::exit(1);
    }
    // Build tools the run's AUR builds left behind: offered once everything the
    // run changed is finished and journaled.
    commands::aur_install::offer_build_tool_removal();
}

/// emrac asks for sudo itself when a step needs it, so running the whole
/// program as root is almost never what you want. Said before the arguments
/// are parsed, so `sudo emrac --help` hears it too. The commands that are
/// meant for root (the audit watch, the ledger helper) and `completion` stay quiet.
fn warn_if_root() {
    let first = std::env::args().skip(1).find(|a| !a.starts_with('-'));
    let meant_for_root = matches!(
        first.as_deref(),
        Some("ledger" | "ledger-append" | "completion" | "policy-helper")
    );
    if !meant_for_root && emrac_core::ledger::running_as_root() {
        emrac_core::say_err!(emrac_core::Voice::Warns, "{}", cli::ROOT_WARNING);
    }
}

/// Looks, from the config, the `--color` flag, and whether output must stay plain.
/// How the help pages look, decided before the arguments are parsed: from the
/// config, the environment and `--color`, `--json` and `--quiet` as they are
/// typed.
fn early_style() -> emrac_core::style::Style {
    use emrac_core::style::{Env, Mode, Style};
    let config = Config::load().unwrap_or_default();
    let mut settings = config.clui.settings();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        let value = if args[i] == "--color" {
            i += 1;
            args.get(i).map(String::as_str)
        } else {
            args[i].strip_prefix("--color=")
        };
        match value {
            Some("always") => settings.color = Mode::Always,
            Some("never") => settings.color = Mode::Never,
            Some("auto") => settings.color = Mode::Auto,
            _ => {}
        }
        i += 1;
    }
    settings.plain_output = args
        .iter()
        .any(|a| matches!(a.as_str(), "--json" | "--quiet" | "-q"))
        || config.flags.json
        || config.flags.quiet;
    Style::resolve(&settings, &Env::current(false))
}

/// Whether the last line (emrac's own time, CPU and memory) is wanted: `clui.timing`
/// is `auto` on a terminal, `always` unless `--json` or `--quiet`, or `never`.
/// `feeds_others` is a command whose output another program reads (a completion
/// script, a prompt's `status --short`): on `auto` it has the line only when its
/// output goes to the terminal too, so `source <(emrac completion zsh)` and
/// `$(emrac status --short)` in a prompt stay quiet.
fn timing_decision(json_or_quiet: bool, feeds_others: bool) -> bool {
    use emrac_core::style::{Mode, Style};
    use std::io::IsTerminal;
    let config = Config::load().unwrap_or_default();
    let quiet = json_or_quiet || config.flags.json || config.flags.quiet;
    match Mode::parse(&config.clui.timing).unwrap_or_default() {
        Mode::Never => false,
        Mode::Always => !quiet,
        Mode::Auto => {
            Style::stderr().fancy && !quiet && !(feeds_others && !std::io::stdout().is_terminal())
        }
    }
}

fn timing_wanted(cli: &Cli) -> bool {
    let feeds_others = matches!(
        &cli.command,
        Commands::Completion { .. } | Commands::Status { short: true, .. }
    );
    timing_decision(cli.json || cli.quiet, feeds_others)
}

/// The line for a run clap ended itself (`--help`, `--version`, a usage error):
/// the sampler was never started, so it is the CPU time.
fn early_timing(ok: bool, helped: bool) {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |long: &str, short: &str| args.iter().any(|a| a == long || a == short);
    let quiet = args
        .iter()
        .any(|a| a == "--json" || a == "--quiet" || a == "-q");
    let bare = helped && args.iter().all(|a| a.starts_with('-')) && !flag("--version", "-V");
    let name = if flag("--help", "-h") || bare {
        "help"
    } else if flag("--version", "-V") {
        "version"
    } else {
        args.iter()
            .find(|a| !a.starts_with('-'))
            .map_or("emrac", String::as_str)
    };
    if timing_file().is_some() || timing_decision(quiet, false) {
        print_timing(name, ok);
    }
}

/// Where `emrac perfmark` wants this run's figures.
fn timing_file() -> Option<std::path::PathBuf> {
    std::env::var_os("EMRAC_TIMING_FILE").map(std::path::PathBuf::from)
}

/// `✔ status in 0.31 s · cpu 0.24 s · 14 MiB`, on standard error, at the end.
fn print_timing(name: &str, ok: bool) {
    use emrac_core::style::{Role, Style};
    let sample = emrac_core::latency::finish();
    if let Some(file) = timing_file() {
        let timing = emrac_core::perfmark::ChildTiming::from_sample(&sample);
        let _ = std::fs::write(file, serde_json::to_string(&timing).unwrap_or_default());
        return;
    }
    let st = Style::stderr();
    let g = st.glyphs();
    let (role, mark) = if ok {
        (Role::Ok, g.ok)
    } else {
        (Role::Problem, g.problem)
    };
    eprintln!(
        "{} {}",
        st.paint(role, mark),
        st.paint(
            Role::Dim,
            &emrac_core::latency::summary(name, ok, &sample, g.bullet)
        )
    );
}

fn init_style(cli: &Cli) {
    use emrac_core::style::{self, Mode};
    let config = Config::load().unwrap_or_default();
    let mut settings = config.clui.settings();
    if let Some(when) = cli.color {
        settings.color = match when {
            cli::ColorWhen::Auto => Mode::Auto,
            cli::ColorWhen::Always => Mode::Always,
            cli::ColorWhen::Never => Mode::Never,
        };
    }
    settings.plain_output = cli.json || cli.quiet || config.flags.json || config.flags.quiet;
    style::init(settings);
}

fn run(cli: &Cli) -> Result<()> {
    if let Commands::Completion { shell } = &cli.command {
        commands::completion::run(*shell);
        return Ok(());
    }

    if let Commands::Bundle {
        command: BundleCommand::Verify { dir },
    } = &cli.command
    {
        return commands::bundle::verify(dir, cli.json);
    }

    if let Commands::Mirrors { command, file } = &cli.command {
        let file = file.as_deref().unwrap_or(commands::mirrors::default_file());
        return match command {
            None => commands::mirrors::list(file, cli.json),
            Some(MirrorsCommand::Test { limit, jobs }) => {
                commands::mirrors::test(file, *limit, *jobs, cli.json)
            }
            Some(MirrorsCommand::Rank { keep, write, apply }) => commands::mirrors::rank(
                file,
                *keep,
                write.as_deref(),
                *apply,
                cli.yes || Config::load().map(|c| c.flags.yes).unwrap_or(false),
                cli.json,
            ),
        };
    }

    // These print fixed text or the command definitions: no libalpm handle.
    match &cli.command {
        Commands::Man {
            command,
            roff,
            generate,
        } => return commands::helppages::man(command, *roff, generate.as_deref()),
        Commands::Ui { theme, demo } => return commands::ui::run(theme.as_deref(), *demo),
        Commands::Docs { open } => return commands::helppages::docs(*open),
        Commands::License { full } => {
            commands::helppages::license(*full);
            return Ok(());
        }
        Commands::Credits => {
            commands::helppages::credits();
            return Ok(());
        }
        Commands::Support { open } => return commands::helppages::support(*open),
        Commands::Feedback { open } => return commands::helppages::feedback(*open),
        // neither of these needs libalpm: they read files and run emrac itself
        Commands::Emracfetch => return commands::emracfetch::run(cli.json),
        Commands::Perfmark {
            runs,
            warmup,
            full,
            save,
            against,
            list,
            cmd,
        } => {
            return commands::perfmark::run(&commands::perfmark::Args {
                list: *list,
                runs: *runs,
                warmup: *warmup,
                full: *full,
                save: save.as_deref(),
                against: against.as_deref(),
                cmd,
                json: cli.json,
            })
        }
        _ => {}
    }

    if let Commands::Ledger { command } = &cli.command {
        return match command {
            LedgerCommand::Events { ack } => commands::ledger::events(ack.as_deref(), cli.json),
            LedgerCommand::Watch {
                command: WatchCommand::Install,
            } => commands::ledger::watch_install(cli.dry_run),
        };
    }

    if let Commands::Find {
        query,
        installed,
        print,
    } = &cli.command
    {
        return commands::find::run(query.as_deref(), *installed, *print);
    }

    if let Commands::Oops = &cli.command {
        return commands::oops::run(cli.dry_run);
    }

    if let Commands::LedgerAppend = &cli.command {
        return commands::ledger::append_from_stdin();
    }

    // `emrac status` asks libalpm only when pacman has changed its databases since
    // the answer was last kept; otherwise there is no handle to open at all, which is
    // what lets a prompt call `status --short` on every line.
    if let Commands::Status { all, short } = &cli.command {
        if let Some(facts) = emrac_core::status_gather::quick() {
            return commands::status::show(&facts, *all, *short, cli.json);
        }
    }

    // The local file policy needs no libalpm handle of its own (the helper
    // opens what it needs), so it is dispatched before the sources are built.
    match &cli.command {
        Commands::Override { command } => return commands::policy::override_cmd(command, cli.json),
        Commands::Divert { command } => return commands::policy::divert_cmd(command, cli.json),
        Commands::Policy { command } => return commands::policy::policy_cmd(command, cli.json),
        Commands::PolicyHelper { verb } => return commands::policy::helper(verb),
        _ => {}
    }

    if let Commands::History {
        limit,
        since,
        archive,
        command,
    } = &cli.command
    {
        return match command {
            None => commands::history::run(*limit, since.as_deref(), *archive, cli.json),
            Some(HistoryCommand::Archive { older_than }) => {
                commands::history::archive(older_than, cli.dry_run, cli.json)
            }
            Some(HistoryCommand::Verify { repair, against }) => {
                commands::history::verify(*repair, against.as_deref(), cli.json)
            }
            Some(HistoryCommand::Recover) => commands::history::recover(cli.dry_run, cli.json),
            Some(HistoryCommand::Anchor) => commands::history::anchor(cli.json),
            Some(HistoryCommand::Sync) => commands::ledger::sync_interactive(cli.json),
            Some(HistoryCommand::Ack { ids, failed }) => {
                commands::history::ack(ids, *failed, cli.json)
            }
        };
    }

    // Listing, showing and deleting snapshots only touch emrac's own files.
    if let Commands::Snapshot {
        command:
            Some(
                command @ (SnapshotCommand::List
                | SnapshotCommand::Show { .. }
                | SnapshotCommand::Delete { .. }),
            ),
    } = &cli.command
    {
        return commands::snapshot::run_stored(command, cli.json);
    }

    // Listing and removing pins only touch emrac's own file.
    if let Commands::Pin { pkgs, .. } = &cli.command {
        if pkgs.is_empty() {
            return commands::pin::list(cli.json);
        }
    }
    if let Commands::Unpin { pkgs } = &cli.command {
        return commands::pin::unpin(pkgs, cli.json);
    }

    // `self check` is for the day pacman or the config is broken: it reads
    // files and nothing else, so it runs before either is needed.
    if let Commands::SelfCmd { command } = &cli.command {
        let cfg_flags = Config::load().map(|c| c.flags).unwrap_or_default();
        return match command {
            SelfCommand::Check => commands::self_cmd::check(cli.json),
            SelfCommand::Diagnose { online } => {
                commands::self_cmd::diagnose(*online, cli.offline || cfg_flags.offline, cli.json)
            }
            SelfCommand::Upgrade { skip_tests } => commands::self_cmd::upgrade(
                cli.dry_run || cfg_flags.dry_run,
                cli.yes || cfg_flags.yes,
                cli.offline || cfg_flags.offline,
                *skip_tests,
                cli.json,
            ),
            SelfCommand::Downgrade {
                version,
                tag,
                skip_tests,
            } => commands::self_cmd::downgrade(
                version.as_deref(),
                tag.as_deref(),
                cli.dry_run || cfg_flags.dry_run,
                cli.yes || cfg_flags.yes,
                cli.offline || cfg_flags.offline,
                *skip_tests,
                cli.json,
            ),
            SelfCommand::Sync => commands::self_cmd::sync(
                cli.dry_run || cfg_flags.dry_run,
                cli.offline || cfg_flags.offline,
                cli.json,
            ),
            SelfCommand::News { all } => commands::self_cmd::news(*all, cli.json),
        };
    }

    // The Arch news needs neither pacman nor libalpm.
    if let Commands::News { command, all } = &cli.command {
        let flags = Config::load().map(|c| c.flags).unwrap_or_default();
        return match command {
            Some(NewsCommand::Ack) => commands::news::ack(cli.offline || flags.offline, cli.json),
            None => commands::news::show(*all, cli.offline || flags.offline, cli.json),
        };
    }

    // Auditing files on disk needs no pacman or libalpm.
    if let Commands::Audit { targets } = &cli.command {
        if targets.iter().all(|t| commands::audit::is_path(t)) {
            return commands::audit::run(None, targets, cli.json);
        }
    }

    // `config` doesn't need a working pacman/alpm setup — handle it before
    // paying for `Sources::init()`.
    if let Commands::Config { command } = &cli.command {
        return commands::config::run(command);
    }

    let config = Config::load()?;
    // Config only ever raises the effective default (a flag on the CLI has
    // no way to turn one of these back off) — see docs/plan/r1/u1-config.md.
    let offline = cli.offline || config.flags.offline;
    let yes = cli.yes || config.flags.yes;
    let dry_run = cli.dry_run || config.flags.dry_run;
    let json = cli.json || config.flags.json;
    let quiet = cli.quiet || config.flags.quiet;

    let cache_settings = || commands::cache::Settings {
        dry_run,
        yes,
        json,
        verbose: cli.verbose,
        lean: config.cache.is_lean(),
        keep: config.cache.keep_days,
    };

    let mut sources = Sources::init()?;
    // Without --yes, pacman asks its own questions (conflicts, provider
    // choices, replacements); with it, every question takes its default.
    sources.set_interactive(!yes);

    match &cli.command {
        Commands::SelfCmd { .. } | Commands::News { .. } | Commands::Mirrors { .. } => {
            unreachable!("handled before Sources::init")
        }
        Commands::Search {
            query,
            limit,
            official,
            aur,
        } => commands::search::run(
            &sources,
            query,
            limit.or(config.search.limit),
            *official || config.search.official,
            *aur || config.search.aur,
            offline,
            json,
            quiet,
        ),
        Commands::Info { pkg } => commands::info::run(&sources, pkg, offline, json),
        Commands::Install {
            pkgs,
            review,
            allow_partial,
            source,
            binary,
            expect_plan,
        } => commands::install::run(
            &sources,
            pkgs,
            dry_run,
            yes,
            offline,
            review.skip_pkgbuild || config.review.skip_pkgbuild,
            review.skip_diff || config.review.skip_diff,
            BuildChoice::from_flags(review, &config.build, !yes),
            review.inspect || config.review.inspect_official,
            json,
            *allow_partial,
            expect_plan.as_deref(),
            match (*source, *binary) {
                (true, _) => emrac_core::SourceMode::Source,
                (_, true) => emrac_core::SourceMode::Binary,
                _ => emrac_core::SourceMode::Auto,
            },
        ),
        Commands::Remove {
            pkgs,
            cascade,
            recursive,
            expect_plan,
        } => commands::remove::run(
            &sources,
            pkgs,
            *cascade,
            *recursive,
            dry_run,
            yes,
            json,
            expect_plan.as_deref(),
        ),
        Commands::Purge {
            pkgs,
            cascade,
            recursive,
            expect_plan,
        } => commands::purge::run(
            &sources,
            pkgs,
            *cascade,
            *recursive,
            dry_run,
            yes,
            json,
            expect_plan.as_deref(),
        ),
        Commands::Upgrade {
            pkgs,
            review,
            allow_partial,
            expect_plan,
            ack_news,
            skip_source_builds,
        } => commands::upgrade::run(
            &sources,
            pkgs,
            dry_run,
            yes,
            offline,
            review.skip_pkgbuild || config.review.skip_pkgbuild,
            review.skip_diff || config.review.skip_diff,
            BuildChoice::from_flags(review, &config.build, !yes),
            review.inspect || config.review.inspect_official,
            json,
            quiet,
            config.snapshot.before_upgrade,
            *allow_partial,
            expect_plan.as_deref(),
            *ack_news,
            *skip_source_builds,
        ),
        Commands::Cache { command } => {
            commands::cache::run(&sources, command.as_ref(), cache_settings())
        }
        Commands::CacheClean(args) => commands::cache::run(
            &sources,
            Some(&cli::CacheCommand::Clean(args.clone())),
            cache_settings(),
        ),
        Commands::CacheStats(scopes) => commands::cache::run(
            &sources,
            Some(&cli::CacheCommand::Stats(scopes.clone())),
            cache_settings(),
        ),
        Commands::Pacnew { fetch, command } => commands::pacnew::run(
            &sources,
            *fetch && !offline,
            command.as_ref(),
            dry_run,
            json,
        ),
        Commands::Pin {
            pkgs,
            reason,
            until,
        } => commands::pin::pin(&sources, pkgs, reason.as_deref(), until.as_deref(), json),
        Commands::Unpin { .. } => unreachable!("handled above"),
        Commands::Doctor { report, online } => {
            commands::doctor::run(&sources, *report, *online && !offline, json)
        }
        Commands::Audit { targets } => commands::audit::run(Some(&sources), targets, json),
        Commands::Deps { pkg, recursive } => commands::deps::deps(&sources, pkg, *recursive, json),
        Commands::Rdeps { pkg } => commands::deps::rdeps(&sources, pkg, json),
        Commands::Why { pkg } => commands::deps::why(&sources, pkg, json),
        Commands::Orphans => commands::deps::orphans(&sources, json),
        Commands::Tree {
            pkg,
            depth,
            optional,
        } => commands::deps::tree(&sources, pkg, *depth, *optional, json),
        Commands::Graph {
            pkg,
            depth,
            optional,
            format,
        } => commands::deps::graph(&sources, pkg, *depth, *optional, *format, json),
        Commands::Impact {
            pkg,
            install,
            upgrade,
            ..
        } => commands::deps::impact(&sources, pkg, *install, *upgrade, offline, json),
        Commands::Cycles => commands::deps::cycles(&sources, json),
        Commands::Recommend { args } => commands::recommend::run(&sources, args, offline, json),
        Commands::Timeline { since, pkg } => {
            commands::timeline::run(&sources, since.as_deref(), pkg.as_deref(), json)
        }
        Commands::Export {
            packages,
            config: only_config,
            repos,
            pins,
            output,
        } => commands::exchange::export(
            &sources,
            &config,
            commands::exchange::scope_from(*packages, *only_config, *repos, *pins),
            output.as_deref(),
        ),
        Commands::Import {
            file,
            packages,
            config: only_config,
            repos,
            pins,
        } => commands::exchange::import(
            &sources,
            &config,
            file,
            commands::exchange::scope_from(*packages, *only_config, *repos, *pins),
            dry_run,
            yes,
            offline,
            json,
        ),
        Commands::BugReport { open } => commands::helppages::bug_report(&sources, *open),
        Commands::Bundle { command } => match command {
            BundleCommand::Create { dir, pkgs, target } => {
                commands::bundle::create(&sources, dir, pkgs, target.as_deref(), json)
            }
            BundleCommand::Apply { dir } => {
                commands::bundle::apply(&sources, dir, dry_run, yes, json)
            }
            BundleCommand::Verify { .. } => unreachable!("handled above"),
        },
        Commands::Stats { since } => commands::stats::run(&sources, since.as_deref(), json),
        Commands::Benchmark {
            pkg,
            exe,
            runs,
            history,
            cmd,
            against_official,
        } => commands::benchmark::run(
            &sources,
            commands::benchmark::Args {
                pkg,
                exe: exe.as_deref(),
                runs: *runs,
                show_history: *history,
                cmd: cmd.as_deref(),
                against_official: *against_official,
                offline,
            },
            yes,
            json,
        ),
        Commands::Score {
            pkg,
            details,
            weights,
            care,
        } => {
            let base = config.score.weights();
            commands::score::run(
                &sources,
                pkg,
                *details,
                commands::score::Asked {
                    base,
                    weights: weights.as_deref(),
                    care: care.as_deref(),
                },
                offline,
                json,
            )
        }
        Commands::Vulns {
            all,
            fixable,
            check,
            command,
        } => commands::vulns::run(
            &sources,
            command.as_ref(),
            commands::vulns::Options {
                all: *all,
                fixable: *fixable,
                check: *check,
            },
            offline,
            json,
        ),
        Commands::Explain { pkg } => commands::explain::run(&sources, pkg, offline, json),
        Commands::Report => commands::report::run(&sources, json),
        Commands::Snapshot { command } => {
            commands::snapshot::create(&sources, command.as_ref(), json)
        }
        Commands::Eta { pkgs } => commands::eta::run(&sources, pkgs, offline, json),
        Commands::Status { all, short } => commands::status::run(&sources, *all, *short, json),
        Commands::Strays { local, all, path } => commands::strays::run(&commands::strays::Args {
            local: *local,
            generated: *all,
            path: path.as_deref(),
            json,
        }),
        Commands::Linkcheck { upgrade, symbols } => {
            commands::linkcheck::run(&sources, *upgrade, *symbols, offline, json)
        }
        Commands::Bisect {
            good,
            bad,
            test,
            analyze,
        } => commands::bisect::run(
            &sources,
            &commands::bisect::Args {
                good,
                bad: bad.as_deref(),
                test: test.as_deref(),
                dry_run,
                analyze: *analyze,
                yes,
                offline,
            },
        ),
        Commands::Restore { name, prune } => {
            commands::restore::run(&sources, name, *prune, dry_run, yes, offline, json)
        }
        Commands::Verify { pkgs } => commands::verify::run(&sources, pkgs, json),
        Commands::FromSource { command } => commands::from_source::run(
            &sources,
            command.as_ref(),
            BuildChoice::from_flags(&cli::AurReviewFlags::default(), &config.build, !yes),
            json,
        ),
        Commands::Rebuild {
            pkgs,
            check,
            stale,
            ack,
            unack,
            reason,
            skip_pkgbuild,
            skip_diff,
            accept_risks,
            no_sandbox,
            allow_network,
        } => {
            let choice = BuildChoice {
                accept_risks: *accept_risks,
                no_sandbox: *no_sandbox,
                allow_network: *allow_network,
                interactive: !yes,
                limits: Limits::from_config(&config.build),
                force: true,
                remove_tools: commands::aur_install::RemoveTools::from_config(&config.build),
                allow_partial: false,
            };
            if *ack || *unack {
                return commands::rebuild::acknowledge(
                    &sources,
                    pkgs,
                    *ack,
                    reason.as_deref(),
                    cli.json,
                );
            }
            commands::rebuild::run(
                &sources,
                pkgs,
                *check,
                *stale,
                dry_run,
                yes,
                offline,
                *skip_pkgbuild || config.review.skip_pkgbuild,
                *skip_diff || config.review.skip_diff,
                choice,
                json,
            )
        }
        Commands::Reinstall {
            pkgs,
            accept_risks,
            no_sandbox,
            allow_network,
        } => {
            let choice = BuildChoice {
                accept_risks: *accept_risks,
                no_sandbox: *no_sandbox,
                allow_network: *allow_network,
                interactive: !yes,
                limits: Limits::from_config(&config.build),
                force: false,
                remove_tools: commands::aur_install::RemoveTools::from_config(&config.build),
                allow_partial: false,
            };
            commands::reinstall::run(&sources, pkgs, dry_run, yes, offline, choice, json)
        }
        Commands::Confevolve {
            apply,
            revert,
            update,
            log,
        } => commands::confevolve::run(
            &sources,
            commands::confevolve::Options {
                apply: *apply,
                revert: revert.as_deref(),
                update: *update,
                log: *log,
                offline,
                json,
                yes,
            },
        ),
        Commands::Capsule { command } => match command {
            CapsuleCommand::Create { file, pkgs } => {
                commands::capsule::create(&sources, file, pkgs, json)
            }
            CapsuleCommand::Show { file } => commands::capsule::show(file, json),
            CapsuleCommand::Enter {
                file,
                net,
                rw,
                rebuild,
                command,
            } => {
                commands::capsule::enter(&sources, file, command, *net, *rw, *rebuild, offline, yes)
            }
            CapsuleCommand::Rm { file } => commands::capsule::remove(file),
        },
        Commands::Ghost { pkgs, command } => {
            commands::ghost::run(&sources, pkgs, command, offline, dry_run, yes)
        }
        Commands::Build { targets, review } => commands::build::run(
            &sources,
            targets,
            review.skip_pkgbuild || config.review.skip_pkgbuild,
            review.skip_diff || config.review.skip_diff,
            yes,
            BuildChoice::from_flags(review, &config.build, !yes),
            json,
        ),
        Commands::Downgrade { pkg, version, list } => {
            if *list {
                commands::downgrade::list(&sources, pkg, offline, json)
            } else {
                commands::downgrade::run(
                    &sources,
                    pkg,
                    version.as_deref(),
                    dry_run,
                    yes,
                    offline,
                    json,
                )
            }
        }
        Commands::Rollback { tx } => commands::rollback::run(
            &sources,
            Which::Rollback(tx.as_deref()),
            dry_run,
            yes,
            offline,
            json,
        ),
        Commands::Undo => {
            commands::rollback::run(&sources, Which::Rollback(None), dry_run, yes, offline, json)
        }
        Commands::Redo => {
            commands::rollback::run(&sources, Which::Redo, dry_run, yes, offline, json)
        }
        Commands::Config { .. }
        | Commands::Completion { .. }
        | Commands::History { .. }
        | Commands::Ledger { .. }
        | Commands::Override { .. }
        | Commands::Divert { .. }
        | Commands::Policy { .. }
        | Commands::PolicyHelper { .. }
        | Commands::Man { .. }
        | Commands::Docs { .. }
        | Commands::Ui { .. }
        | Commands::License { .. }
        | Commands::Credits
        | Commands::Support { .. }
        | Commands::Feedback { .. }
        | Commands::Emracfetch
        | Commands::Perfmark { .. }
        | Commands::Find { .. }
        | Commands::Oops
        | Commands::LedgerAppend => {
            unreachable!("handled above")
        }
    }
}
