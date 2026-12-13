# What goes into r4, and what comes right after

Decided 2026-12-13. Each feature has an idea note in [`research/ideas/`](../../../research/ideas)
that checked it against prior art, measured what could be measured, and described a smaller
version; this plan takes that smaller version as the starting point and does not repeat the notes.

## r4

**r4 = r3 + u1–u40**: everything built since r3, the way r3 was r2 plus everything below it. That is
the 35 updates already built (u1–u35) and five more, built as slices u36 to u40 (the numbers keep
counting until the tag), then released with `dev/release.sh`.

| Slice | Feature | Smallest version (from its idea note) | Idea note |
|---|---|---|---|
| u36 | **Measure flags, then promote** | `benchmark` compares a source build made with the user's own flags against the official binary on a command line the user gives, with a stated error margin, and `recommend` uses the result instead of the unmeasured +25 points for native flags. Report only; no automatic promotion. | [`flag-autotune.md`](../../../research/ideas/flag-autotune.md) |
| u37 | **Ghost install** (`emrac ghost <pkg>`) | A shell in which the package and its missing dependencies appear installed, through a bubblewrap overlay over `/usr`, and gone on exit; official packages only at first; nothing in the history or the pacman database. | [`ghost-install.md`](../../../research/ideas/ghost-install.md) |
| u38 | **Environment capsule** (`emrac capsule`) | `create` writes a lock-file recipe from a snapshot (exact versions, checksums, flags; no secrets); `enter` builds a private package root without root and opens a shell in it. Official packages first; AUR packages through `bundle`. | [`capsule.md`](../../../research/ideas/capsule.md) |
| u39 | **Config migration** (`emrac confevolve`) | After an upgrade, read the user's own config with a real parser and name the keys the new version removed or renamed, from declarative migration tables; propose a rewrite on a copy, applied only on confirmation and recorded so `undo` reverts it. A first table of a few changes that can be checked against the project's own documentation. | [`confevolve.md`](../../../research/ideas/confevolve.md) |
| u40 | **Symbol-level ABI check** | Before a library upgrade, compare the incoming package's exported dynamic symbols with what the installed AUR and `~/.local` programs import, and name the programs and symbols in the upgrade plan; an advice, never a stop. A small, bounds-checked ELF reader (no new command: it extends `rebuild --check` and the plan). | [`abi-symbol-check.md`](../../../research/ideas/abi-symbol-check.md) |

### Why this order

1. **u36 first.** It extends two commands that exist (`benchmark`, `recommend`) and needs no new
   machinery, so it is the cheapest way to start and it removes an unmeasured guess from
   `recommend`.
2. **u37 before u38.** Ghost install settles how a package root is unpacked, how its
   dependencies are found and which post-install hooks are run inside a namespace. The capsule
   needs exactly that, and adds a lock file and a private package database on top.
3. **u39 before u40.** It is the most open-ended (a parser per format and a table that someone has to
   keep right), so it is scoped to what can be verified when it is written and is not allowed to
   hold the release up beyond its engine and the first verified rules.
4. **u40 last, then the tag.** The ABI check is self-contained (an ELF reader and a comparison
   against what is installed) and closes the cycle because it changes the upgrade plan, the part
   every user sees, so it gets the longest real-world use before the tag.

### Rules for every slice

- A plan document in this folder, written before the code: `u36-measure-flags.md` and so on.
- Tests for each rule, and a real run on a machine, not only unit tests: slices that touch the
  system (ghost, capsule) get an end-to-end script in `dev/e2e/` that runs in the container.
- The changelog entry (`## Slice uNN (after r3) — date — title`) is what the page, the counts and
  the status files follow from (`dev/site-sync.py`); the plan doc, the feature-table row and
  its counts are still written by hand.
- Text that comes from outside (a package's files, a hook, upstream notes) goes through
  `style::defang` where it enters, as in u34.
- No scripting anywhere (see `research/notes/project-decisions.md`): migration tables, recipes and
  lock files are declarative.
- A speed pass before the tag: `emrac perfmark --full --save r4-start` at the start of the
  cycle's last slice and `--against` at the end.

### Cutting r4

When u36–u40 are done: `dev/release.sh prepare r4 0.4.0 "<summary>"` (bumps the version, writes
`docs/releases/r4.md`, tags locally), review, push the tag; the pipeline checks, asks for approval,
publishes, and `dev/site-sync.py` turns the page's "After r3" drawer into the r4 drawer. By hand:
the release notes and what the README's status paragraph says the release added (its slice, version, date and links, and the AUR package values, are derived). (The first real run of
the automatic part.)

## After r4: the next cycle (u1 to u3)

(Two small updates were made first and took u1 and u2: `doctor` says when a newer release is out, and releases are always signed. The three below are u3 to u5 now; their plans go in `docs/plan/r4/` under those numbers.)

Numbers start again at u1 once r4 is tagged. These are smaller and arrive as ordinary updates on
top of r4 (so they go into r5); their plans go in `docs/plan/r4/`.

| Slice | Feature | Idea note |
|---|---|---|
| u1 | **`emrac which` and `files sync`**: which package owns a command or path, from the file databases; an opt-in sync (about 52 MiB) that also lets the hook and config previews stop saying "could not be checked"; a shell hook for command-not-found later. | [`command-not-found.md`](../../../research/ideas/command-not-found.md) |
| u2 | **Release-notes links and an opt-in watch-list**: a release-notes link in the upgrade plan for packages on known forges (no network); a watch-list whose upstream notes are fetched and quoted verbatim. | [`release-notes-digest.md`](../../../research/ideas/release-notes-digest.md) |
| u3 | **Signed-commit trust for the AUR**: verify the signed commits of an AUR checkout, pin each package's signing key on first use, a high signal when it changes. | [`aur-attestation.md`](../../../research/ideas/aur-attestation.md) |

(The order of u1–u3 is open; it is the order they were listed in, easiest first.)

## Open questions

- Does r4 also carry the AUR-defense theme that the older plan labelled "r4"
  (`docs/feats/aur-defense-feat.md`)? This scope says no: u3 above is its smallest first slice and
  it arrives after r4. Say if that should change.
- Is "ghost" and "capsule" for official packages only acceptable for r4, with AUR packages through
  `bundle` or later?
- The config-migration tables: should they ship inside the binary, or as data files the package
  installs, so a table can be corrected without a release?
