# Emrac

<img align="left" width="250" src="/assets/emrac.png" alt="emrac">

An auditable and reversible package management platform for Arch Linux that plans, audits, confines and records every change: a safety and UX layer over pacman, makepkg, libalpm, PKGBUILD and the AUR. Today it serves the people who install and upgrade packages, through one CLI over the official repositories and the AUR. The platform is meant to grow to serve the maintainers who build and publish packages, with pipelines for checking and publishing them (planned).

---

Status: **Slice r4** (version 0.4.0, released 2026-12-14; the release notes are in [`docs/releases/r4.md`](./docs/releases/r4.md)). r4 is r3 plus forty updates. You can try a package without installing it (`ghost`) and record an environment as a recipe that rebuilds without root and runs with no network (`capsule`); `confevolve` names the settings in your config files that an installed version removed or renamed, from rules and from the programs' own checks run in a read-only sandbox, with a signed rules feed that is built but not published yet; `linkcheck --symbols` names the programs that import a library symbol an upgrade drops; `benchmark --against-official` times your own build against the repository's; and text from outside is shown, not obeyed. Before them: `recommend` and `explain` say whether a source build is worth it here (advice only); `stats`, `benchmark` and `timeline` tell what was built, installed and measured; `bisect` finds the transaction that broke something; `export`/`import` and `bundle` move a machine's package set and its offline packages around; `mirrors` ranks your mirrors from a history; the Package Advisor speaks up under a big plan; `man`, `docs`, `bug-report` and friends; and on a terminal a redesigned look (marks, boxes, tables, themes, optional animations: `clui.animations active`, `emrac ui` shows it all). The core loop (`search`, `info`, `install`, `remove`, `upgrade` against the official repos and the AUR) works, with a transaction preview and confirmation before every change, audited and sandboxed AUR builds, history with rollback, health checks, and tools for config files and caches (see Highlights). `r3` is in [`docs/releases/r3.md`](./docs/releases/r3.md). Still missing: the TUI, build profiles, and most of `SPEC.md` Part IV.

| Area | Commands |
|---|---|
| Find & inspect | `status` (what needs attention; `--short` for a prompt), `perfmark` (how fast emrac itself is; `--save NAME` keeps a run in `emrac-perf/`), `search`, `info` (with trust signals for AUR packages), `deps`, `rdeps`, `why`, `orphans`, `tree`, `graph`, `impact`, `cycles`, `news` (Arch news), `recommend` (source or binary, with reasons) |
| Change | `install`, `remove`, `purge`, `upgrade`, `reinstall`, `rebuild` (AUR packages again from source; `--check`, `--stale`), `downgrade`, `build` (AUR/PKGBUILD dir in the sandbox, no install) |
| Undo | `history` (`archive`, `verify`, `ack`, `sync`, `anchor`, `recover`), `report` (what the last upgrade left to do), `ledger` (`events`, `watch install`), `rollback [tx]` / `undo`, `redo`, `snapshot`, `restore <name>` |
| Protect | `doctor` (read-only system health checks), `audit` (read a PKGBUILD or inspect a built package for risky code; runs automatically before AUR builds and again on the built package before it is installed), `pin` / `unpin` (holds with a reason and expiry), `verify` (files vs. pacman's record), `cache` (sizes of the source, build, binary and pacman caches; `clean`, `trim`, `purge` keep what `undo` needs), `pacnew` (tells your edits from upstream's in `.pacnew` files, then keeps, takes, merges or edits each after checking it; every change is recorded and revertible) |
| Setup | `config` (`show`, `get`, `set`, `unset`, `edit`, `refresh`), `completion bash\|zsh\|fish`, `self` (`check`, `diagnose`, `sync`, `news`, `upgrade`, `downgrade`: emrac's own installation and releases) |

Global flags: `--dry-run`, `--yes`, `--offline`, `--json`, `--quiet`. Defaults can be set with `emrac config`.

### Quickstart

```sh
emrac search ripgrep            # official repos + AUR
emrac install ripgrep           # preview, confirm, install
emrac snapshot                  # save the installed set as a restore point
emrac upgrade                   # full upgrade (with `snapshot.before_upgrade`, snapshots first)
emrac undo                      # reverse the last transaction
emrac news                      # Arch news; critical unread news stops an upgrade
emrac rebuild --check           # AUR packages a library update has left behind
emrac report                    # what the last upgrade left to do (reboot, restarts)
emrac verify ripgrep            # are its files still intact?
```

Every mutating command supports `--dry-run`, and the first thing it does is show you the plan. On a terminal every command ends with one line, `✔ status in 0.26 s · cpu 0.21 s · 14 MiB`: how long emrac itself took, its CPU and its peak memory, without the time it waited for pacman, a build, the network or you (`clui.timing never` turns it off).

### Screenshots

Every image is a real run of emrac, grouped; click one for the full size. The single shots are in [`assets/screenshots/parts/`](./assets/screenshots/parts/). Long lists are cut short where noted.

**Plan before every change.** Left: `emrac upgrade --dry-run` (7 of 177 packages shown, then download and disk cost, a time estimate, the update risk and the pre-flight checks). Right: `emrac install ripgrep --dry-run`, and `emrac recommend ripgrep` (source build or binary, with a score and reasons; advice only).

<a href="/assets/screenshots/group-plan.png"><img src="/assets/screenshots/group-plan.png" alt="emrac upgrade --dry-run, install --dry-run and recommend" width="100%"></a>

**An AUR package: find it, check it, read it, then build.** Left: `emrac search ripgrep` (official repos and the AUR together), `emrac info ripgrep`, and `emrac audit ./PKGBUILD` (reads a PKGBUILD without running it; a deliberately bad sample, and a critical finding stops a build, which nothing overrides). Right: `emrac install snav-bin` shows the whole PKGBUILD (lines that fetch or escalate are marked) and asks whether you reviewed it; answered `n` here, so nothing was built or installed.

<a href="/assets/screenshots/group-aur.png"><img src="/assets/screenshots/group-aur.png" alt="emrac search, info, audit and an AUR install showing its PKGBUILD" width="100%"></a>

**Know your system, and the look.** Left: `emrac perfmark` (how fast emrac itself is; read-only, offline), `emrac deps ripgrep`, `emrac cache` and `emrac news` (critical unread items stop an upgrade). Right: `emrac emracf` (a hidden easter egg, also `emracfetch`) and `emrac ui` (the marks, boxes, tables and colours emrac uses on your terminal).

<a href="/assets/screenshots/group-more.png"><img src="/assets/screenshots/group-more.png" alt="emrac perfmark, deps, cache, news, emracf and ui" width="100%"></a>

**In motion.** A scripted typing demo: `search`, a dry-run `install`, `audit` refusing a bad PKGBUILD, an `upgrade` plan and `emracf`. Only the typing is scripted; everything it prints is real emrac output (cropped where noted).

<p align="center"><a href="/assets/demo.gif"><img src="/assets/demo.gif" alt="emrac in a terminal: search, a dry-run install, an audit that refuses a bad PKGBUILD, an upgrade plan, and emracf" width="100%"></a></p>

### Exit codes

| Code | Meaning |
|---|---|
| `0` | Success, including "nothing to do" and a declined confirmation |
| `1` | emrac reported an error (including `verify` finding damaged files) |
| `2` | Command-line usage error (unknown command, missing argument, bad value) |

emrac says what kind of statement each line is with a verb, so you can tell how sure it is and what to do about it:

| Line begins | Means |
|---|---|
| `emrac found:` | a fact it discovered that you can act on (also the heading of a result) |
| `emrac says:` | something failed underneath emrac, not your doing |
| `emrac plans:` / `emrac asks:` | what it is about to do / a question that needs your answer |
| `emrac notes:` | plain information |
| `emrac warns:` | a real risk |
| `emrac suspects:` | a conclusion from weak evidence; it may be wrong |
| `emrac thinks:` | a judgment with its reasons; good evidence, not proof |
| `emrac suggests:` | the next step, usually a command to run |
| `emrac refuses:` | a refusal that nothing overrides (a critical finding, or no answer at all) |
| `emrac confirms:` | something was checked or done, and holds |
| `emrac remembers:` | something recalled from what you did before |

The verb is coloured on a terminal (never when piped, with `NO_COLOR` set, or under `TERM=dumb`). Problems and doubts (`says`, `warns`, `suspects`, `refuses`) go to stderr; results and information go to stdout; `--json` is unchanged.

Errors go to stderr as `emrac found: …` (something you can fix) or `emrac says: …` (something failed underneath); normal output, including `--json`, goes to stdout.

> Emrac uses "Slice i/r/u\<N\>" instead of semver — see `CHANGELOG.md`.

---


## Highlights

- **Plans that match what pacman will do.** The upgrade preview is built from repositories synced just now, and it lists what conflicts and replacements will also remove and which provider pacman will pick, so what you confirm is what happens.
- **AUR builds you can trust a little more.** Each package is reviewed (PKGBUILD or diff), audited for risky code, built in a bubblewrap sandbox (read-only root, empty home, no network unless you allow it, memory, process and time limits), and its built package is inspected before it is installed. Findings are info, warning, high (needs an explicit answer that `--yes` does not give) or critical (refused).
- **Silence is never consent.** pacman asks its own questions unless you pass `--yes`, and a closed terminal or empty stdin is always a no.
- **A history you can check.** Every record links to the one before it by SHA-256, so `history verify` finds the line where one was edited, removed, added or moved. `history archive --older-than 90d` moves old transactions into archive files (never the newest 20, never one a kept rollback names), `history ack` marks a failure as seen without deleting it. This catches accidents and casual edits; someone who can rewrite the whole file can rebuild the chain, which is what the planned root-owned ledger is for.
- **A second copy you cannot edit.** After each change emrac copies the new history lines to `/var/lib/emrac/ledger.jsonl`, a root-owned append-only file (a plain text file anyone can `cat`), through `sudo emrac ledger-append`, which checks every line and does nothing else. `history verify` compares the two, names a record that was changed or deleted, and `history verify --repair` rebuilds your history from the ledger. It stops you, a script or malware without root; it does not stop root, who can lift the flag. `sudo emrac ledger watch install` adds kernel audit rules that record who else touches it (`emrac ledger events`, and `doctor` reports it), and `history anchor` prints a short code to keep elsewhere so that `history verify --against` can show a rewrite or a cut-off tail. What each layer does and does not give is in [`docs/design/ledger.md`](./docs/design/ledger.md). Without sudo emrac carries on and `history sync` catches the ledger up.
- **A cut-off upgrade is not lost.** emrac writes a journal before it hands a plan to pacman and holds a lock on it. After a power loss or a killed terminal, the next run (or `emrac history recover`) reads pacman's log, says which packages were done and which were not reached, and puts it in your history. Design in [`docs/design/journal.md`](./docs/design/journal.md).
- **A check of emrac itself.** `emrac self check` looks at how emrac was installed, its configuration, its history and journal, and the root-run ledger helper, without needing pacman, the network or root.
- **Source or binary, per package.** It builds from PKGBUILD locally when it's worthwhile, installs binaries when it isn't, and tells you why.
- **Trust before you build, news before you upgrade.** AUR packages are shown with signals (a lookalike name, a changed maintainer, sources changed under the same version, changed signing keys); `emrac news` and the upgrade plan show Arch news you haven't seen, and critical news (a breaking change, manual intervention, the kernel, the bootloader, glibc, systemd…) stops the upgrade until you have read it. Each upgrade plan says how risky it is, and a report afterwards says what to restart or reboot. pacman's own database is backed up before every transaction.
- **Rebuild what an update broke.** `emrac rebuild --check` finds AUR packages that need a library gone from your system, or were built before Qt moved on; `emrac rebuild <pkg>` builds them again through the same audited path (binary `-bin` packages are named and left alone: rebuilding them fixes nothing).
- **What you approve is what runs.** Every plan has an id; `--expect-plan` runs only that plan, and a plan you thought about for a while is checked again just before it commits. The id is in your history and in the ledger.
- **Stopped before it breaks.** Before a transaction changes anything, emrac checks free space (also on `/boot` and the EFI partition), the battery, the mirrors and the kernel safety net, and it refuses the classic partial upgrade (installing one package while others have upgrades waiting).
- **See what a change touches.** `emrac tree` and `emrac graph` (Graphviz-ready) show a package's dependencies; `emrac impact <pkg>` says what removing it would break, leave unneeded, stop (services) and free; `emrac cycles` finds packages that require each other.
- **It can update itself, through pacman or in place.** `emrac self upgrade` and `self downgrade` fetch a release named in the checked index, verify its SHA-256, and for the packaged copy build a package and install it with `sudo pacman -U`; a copy nobody owns (`cargo install`, or put in `~/.local/bin`) is replaced in place, with the old file kept and put back if the new one fails. They never touch a file a package owns, take a backup first, and a cut-off run is found next time. Design in [`docs/design/self-upgrade.md`](./docs/design/self-upgrade.md).
- **It knows its own releases.** `emrac self sync` keeps a checked copy of the project's release index (optionally verified against a gpg key you trust) and `emrac self news` shows what is new, from that copy; nothing is updated behind your back. Design in [`docs/design/release-index.md`](./docs/design/release-index.md).
- **Undo that works after a real upgrade.** `history`, `undo` / `redo`, `downgrade`, `reinstall`, `snapshot` and `restore` reverse changes using files from the pacman cache, the AUR build folder, the repositories or the Arch Linux Archive, after checking the system is still in the state they expect.
- **Conflicts are explained, not dumped.** When an AUR build stops because one package conflicts with another that something still requires, emrac says which, why, and whether the swap looks safe, and offers it (default no).
- **`.pacnew` files without guesswork.** `emrac pacnew` compares the file the old package shipped, your file and the new one, so your edits are told from upstream's. It merges what is safe, checks the result before applying it (sudoers, sshd_config, pacman.conf, fstab, the mirrorlist, JSON, shell-sourced files), saves both files, records every change and can revert it.
- **Caches you can trim safely.** `emrac cache` shows the source, build, binary and pacman caches; `clean` keeps what `undo` needs, and `--lean` keeps one rollback set instead of every file pacman downloaded.
- **Health checks with a fix for each finding.** `emrac doctor` checks dependencies, databases, pending upgrades against fresh repositories, the running kernel, disk, caches, orphans, `.pacnew` files, failed units, pins and the sandbox, and can write a sanitized bug report.
- **Holds that remember why.** `pin` holds a package back from `upgrade` with a reason and an expiry date.
- **Tested against a real pacman.** 1089 automated tests run on every change, and each command that changes the system was also run against a real pacman in a container; the changelog says what was seen for each slice.
- **No telemetry.** emrac talks only to your mirrors, the AUR and the Arch Linux Archive, and only when a command needs them.
- **Source Suitability Score & ETA engine** — `recommend`, `explain`, `score` and `eta` estimate build time, download size and performance gain per package before you commit, refined by local build history. Still planned: per-phase estimates for builds with no history.
- **One interface, every source** — official repos and the AUR are searched, inspected, and installed the same way today; local/custom repos and locally built packages *(planned)*.
- **CLI and TUI parity** *(planned)* — no capability is exclusive to either interface.
- **Build profiles with inheritance** *(planned)* — reusable compiler/linker/LTO/PGO/march-mtune configurations instead of long flag lists per install.
- **Transactional and reversible** — dry-run previews, rollback, and snapshots for every mutating operation.
- **Maintainer pipelines** *(planned)* — for people who publish packages: a pre-submit check (lint, `.SRCINFO`, clean-sandbox build and tests, AUR guideline checks) before any push, an upstream watcher that prepares a version bump for your approval, and a dashboard for out-of-date flags and rebuilds. Ideas so far; see section 4 of [`ideas.md`](./docs/feats/ideas.md).
- **Integrated modal editor** *(planned)* — edit PKGBUILDs and configs without leaving the TUI, or fall back to `$EDITOR`.

## Documentation

[`SPEC.md`](./docs/feats/SPEC.md) is the complete specification:

- Vision & philosophy
- Full feature catalog
- Signature features (Install Planner, Explain, Package Score, Build Diff, Conflict Resolver, etc.)
- Command catalog, formal grammar (EBNF), and global/per-command option reference
- Architecture and process flowcharts (Mermaid)
- Implementation notes (language, integration strategy, milestone scope)

The technical document (*Layered Client-Side Defenses Against Software Supply-Chain Attacks in Arch Linux and the Arch User Repository Ecosystem*: threat model, design, implementation, verification and evaluation; 78 pages, dark and light) is [on the project page](https://pardhuvarmax.github.io/emrac/paper.html) ([PDF](https://pardhuvarmax.github.io/emrac/paper/Emrac-Technical-Document.pdf)); its LaTeX source is in [`paper/`](./paper/) and a workflow compiles and publishes it when the source changes. The automated tests that pass are listed in [`docs/tests/emrac-tests.rst`](./docs/tests/emrac-tests.rst), generated and kept current by `dev/gen-tests-doc.sh`. Release notes are in [`docs/releases/`](./docs/releases).

## Architecture (planned)

- **Language:** Rust
- **System integration:** hybrid — `libalpm` via FFI for fast read-only queries/indexing; shells out to the real `pacman` and `makepkg` binaries for anything that mutates system state, so pacman's own safety logic stays authoritative.
- **First milestone:** a core CLI loop (`search` / `info` / `install` / `remove` / `upgrade` against official repos + AUR) before the TUI, recommendation engine, build profiles, or integrated editor.
- **Testing:** real install/remove/build flows are exercised in a container or chroot, not against the live host, until the tool has proven itself trustworthy.

See `SPEC.md` Part X for details.

## Installing

On Arch Linux or an Arch-based system, the install script builds a pacman package from the release tarball, after checking its SHA-256 against the value pinned in the script, and installs it with `sudo pacman -U`, so pacman tracks every file and `sudo pacman -Rns emrac` removes it. It never runs as root, asks only for `sudo` where pacman needs it, and cleans up its temporary folder. Read it before you run it:

```sh
curl -fsSLO https://pardhuvarmax.github.io/emrac/install.sh
less install.sh
sh install.sh          # asks before it does anything; --yes skips the questions
```

Or in one step: `curl -fsSL https://pardhuvarmax.github.io/emrac/install.sh | sh`. `sh install.sh --dry-run` shows what it would do, and `sh install.sh --uninstall` removes the package. The AUR package is not published yet.

### Releases and rolling builds

- **Releases** (`r1`, `r2`, …) are the stable cycle: tagged, approved by the maintainer, and signed. The default channel, `stable`, follows only these.
- **Updates** (`u1`, `u2`, …) are rolling. Each update that lands on `main` and passes CI becomes a signed build, with no tag, listed with the newest ten on the [rolling builds page](https://pardhuvarmax.github.io/emrac/rolling.html). To follow them: `emrac config set self.channel rolling`, then `emrac self sync` and `emrac self upgrade`. A rolling build is version `0.<release>.<update>` (for example `0.4.5`): newer than the release it follows and older than the next one, so a rolling user moves on to the next release when it comes. `emrac config set self.channel stable` goes back.
- **What a rolling signature means:** the build came out of this project's pipeline after CI passed. No person reviews or approves it, as a release is. Use `rolling` only if you accept that.

The release index and the rules feed are signed by one release key (fingerprint `694F740987F3AC93866B1C40051CEA2E7380B04A`). Builds from the rolling channel on, and the release after r4, have its public part built in and require a signature by default (`self.allow_unsigned` is the explicit way out); r4 itself does not, but can be told to with `self.signing_key` and `self.require_signature`.

## Building

Requirements:

- A recent Rust toolchain (`cargo`, `rustc`)
- `libalpm` development headers (`pacman.pc`/`alpm.h` — already present on any Arch system with `pacman` installed)
- `clang`/`libclang` — the `alpm` crate generates its FFI bindings at build time (via `bindgen`) against whatever libalpm version is actually installed, rather than shipping bindings pinned to one version

```sh
cargo build --workspace
cargo run --bin emrac -- search ripgrep
cargo run --bin emrac -- info ripgrep --json
cargo run --bin emrac -- install ripgrep --dry-run   # preview only, safe on any machine
cargo run --bin emrac -- upgrade --dry-run           # preview only, safe on any machine
```

For a release build that does not embed your home directory or the cargo registry path in the binary, use `dev/release-build.sh` (it passes `--remap-path-prefix` for you).

`install`/`remove`/`upgrade` preview (`--dry-run`) is read-only and safe to run directly. Actually running them mutates real system state via `sudo pacman`/`makepkg` — see [`dev/README.md`](./dev/README.md) for the disposable container used to test that without touching your host.

## License

emrac is free software, licensed under the GNU General Public License, version 3 or (at your option) any later version (`GPL-3.0-or-later`); the full text is in [`LICENSE`](./LICENSE). It links `libalpm` and the `alpm` crates, which are GPL, so the program as a whole has to be distributed under GPL-compatible terms.

Copyright (C) 2026 Emrac contributors. This program comes with ABSOLUTELY NO WARRANTY; see the license for details.
