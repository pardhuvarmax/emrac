# Research

What was looked up, measured and decided while building emrac, kept in one place.
Findings here are notes; the design that follows from them is in [`docs/design/`](../docs/design)
and the plans in [`docs/plan/`](../docs/plan).

## What is here, and what is not

All of it is first-hand work done with the tools on this machine: binary analysis
(Ghidra through REA), `strace` of a real transaction, and running the real tools to
get ground truth. There are **no papers and no PDFs** in this research: nothing in the
stored work sessions was read from a paper, none of the later web reading turned up one
that was read, and none is invented here. Where a
source is a manual page or a man-page-only reading, the note says so.

The work sessions that built r1 to r3 are not stored any more (only the sessions from
2026-11-18 to 2026-12-11 and 2026-12-13 are, and they are implementation work: code,
tests, docs, packaging). So the research below is what survived in the repository, in
the project notes, and in those sessions.

## Studies of other package managers and of pacman itself

Each note says what subject (exact version) it studied, the method, and how sure each
statement is (`[bin]` read from the binary, `[man]` from the manual only, `[?]` not
confirmed). They describe behavior in prose; no decompiled code is reproduced.

| Note | Question it answers | Method |
|---|---|---|
| [`vercmp.md`](./vercmp.md) | How pacman compares versions (split into epoch, version and release; the order they are compared in; when a missing release counts) | Ghidra on `libalpm.so.16.0.1`, every row re-run on the real `vercmp` |
| [`dpkg-versions.md`](./dpkg-versions.md) | How dpkg compares versions | `dpkg` 1.23.11 in a throwaway container, ground truth from `dpkg --compare-versions` |
| [`rpm-versions.md`](./rpm-versions.md) | How RPM compares versions (`rpmvercmp`) | `librpmio.so.10.7.0`, ground truth through `rpm --eval` |
| [`version-truth-table.txt`](./version-truth-table.txt) | The same version pairs through dpkg and RPM side by side | the two runs above |
| [`pacman-commit-order.md`](./pacman-commit-order.md) | What pacman locks, writes and syncs during a transaction, and in what order | dynamic `strace -f` of `pacman -S` and `-R` in a container |
| [`alpm-hooks.md`](./alpm-hooks.md) | How libalpm finds, orders, runs and fails hooks | Ghidra on `libalpm`, cross-read with `alpm-hooks(5)` |

The plan these follow from is [`docs/feats/rea-research-plan.md`](../docs/feats/rea-research-plan.md)
(read first, reverse engineer second; findings are hypotheses until a test confirms
them; implement from behavior, not from code; REA output informs a design note and
never decides anything at runtime).

## Articles and outside sources (2026-12-13)

Reading done on the web about what other projects do and what happened in the AUR,
written up with a label on every statement saying whether the page was **read**, only
seen in a **search summary**, or **blocked** (see [`sources.md`](./sources.md) for every
page and how it was checked).

| Note | What it covers |
|---|---|
| [`articles/aur-incident-2026-06.md`](./articles/aur-incident-2026-06.md) | The June 2026 AUR malware campaign: what Arch's advisory and two articles say, where they disagree, and what it means for emrac's AUR checks |
| [`articles/transaction-history-in-other-managers.md`](./articles/transaction-history-in-other-managers.md) | dnf5 `history` (undo, redo, rollback, store, JSON), Nix generations and the atomic symlink switch, snapshot-based rollback |
| [`articles/reproducible-builds-and-rebuilderd.md`](./articles/reproducible-builds-and-rebuilderd.md) | What rebuilderd does and does not prove, the `rebuildctl` queries, and a trust signal for official packages |
| [`articles/pacman-7-and-libalpm.md`](./articles/pacman-7-and-libalpm.md) | pacman 7.0's download user and local repositories, the 7.1.x sandbox changes (unconfirmed), and what that means for the `alpm` crate |
| [`articles/aur-helpers-and-review.md`](./articles/aur-helpers-and-review.md) | How paru handles review (and its 2.2.1 hardening), and two things checked in emrac's own code |
| [`ideas/ideas-from-research.md`](./ideas/ideas-from-research.md) | Ideas that came out of it, grouped, each with its evidence, what emrac already has and a rough cost; plus what was considered and not taken up |
| [`ideas/aur-attestation.md`](./ideas/aur-attestation.md) | A proposed signed author and safety attestation for AUR packages (with its TOML and PDF forms): what it says, what checks out, why a self-signed declaration cannot stop a malicious author, and a smaller version built on signed commits and first-use key pinning |
| [`ideas/gpu-compute.md`](./ideas/gpu-compute.md) | A proposed optional GPU compute layer, set against a `perfmark --full` measurement of every command: why it does not pay off, what to do about speed instead, and the one separable part (build device pass-through, off by default) |
| [`ideas/abi-symbol-check.md`](./ideas/abi-symbol-check.md) | A proposed symbol-level ABI check before a library upgrade: prior art (libabigail), what a symbol check can and cannot catch, and the size of the workload on a real machine (1,962 ELF files in 64 AUR packages) |
| [`ideas/ghost-install.md`](./ideas/ghost-install.md) | A proposed "try a package without installing it" in an overlay and namespace: the mechanism was tested with bubblewrap, and the list of things the proposal leaves out (dependencies, hooks, RAM) |
| [`ideas/flag-autotune.md`](./ideas/flag-autotune.md) | A proposed measured compiler-flag search with a promotion gate: what emrac already measures, what published numbers say, and a smaller measure-first path |
| [`ideas/build-witnesses.md`](./ideas/build-witnesses.md) | A proposed peer-published build witness: what `.BUILDINFO` and rebuilderd already provide, why reproducibility does not show a recipe is clean, and a smaller local version |
| [`ideas/confevolve.md`](./ideas/confevolve.md) | A proposed semantic config migration: why the `.pacnew` premise does not match configs that live in `~/.config`, what already exists (`pacdiff`, `emrac pacnew`, per-project converters), and a deterministic detect-then-propose version built on declarative migration tables |
| [`ideas/capsule.md`](./ideas/capsule.md) | A proposed reproducible environment capsule: prior art (`repro-env`), a **tested** rootless package root built by unprivileged pacman in a bubblewrap namespace, and the open questions (scriptlets, downloads, trust of a received capsule) |
| [`ideas/command-not-found.md`](./ideas/command-not-found.md) | A proposed "which package has this command?" lookup and shell hook: what `pkgfile` and `pacman -F` already do, the measured cost of the file databases (about 52 MiB, none synced here), why the AUR cannot be covered, and a smaller `emrac which` first step |
| [`ideas/release-notes-digest.md`](./ideas/release-notes-digest.md) | A proposed breaking-first digest of upstream release notes: measured against a real 210-package upgrade (only about 20 % of the packages point at a forge with release notes), the privacy, rate-limit and honesty problems, and a links-first smaller version |
| [`sources.md`](./sources.md) | Every page used, and whether it was read, blocked, or only seen in a search |

## Decisions and working knowledge

| Note | What it holds |
|---|---|
| [`notes/project-decisions.md`](./notes/project-decisions.md) | Decisions made while building: no scripting at all, plugins as WebAssembly, `emrac pachooks`, the libalpm-commit idea kept for the far future, the AUR-defense review for r4, a speed pass in every release cycle |
| [`notes/dev-workflow.md`](./notes/dev-workflow.md) | How a local development package is built and installed, how the release steps after a tag go, how to run cargo, and how to run emrac from an automated session without handling a password |
| [`notes/terminal-media.md`](./notes/terminal-media.md) | How the README screenshots and the typing demo were made from real emrac output, and what went wrong on the way (so it is not repeated) |

## Tools

[`tools/terminal-media/`](./tools/terminal-media): the scripts behind the README
screenshots and the demo GIF (see its README for how to run them).
