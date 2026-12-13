# Slice u39 (after r3) — `emrac confevolve`: name the settings an upgrade removed

Idea note: [`research/ideas/confevolve.md`](../../../research/ideas/confevolve.md). That note found
the premise wrong as proposed (the configs people break are in `~/.config`, so `.pacnew` never
exists for them) and that "read the changelog and translate" is guessing. This slice builds the
part the note said fits: **declarative migration tables and a real reader, detect first, rewrite
only what is mechanical, on confirmation.**

## What it does

```
emrac confevolve                 list settings in your config files that an installed package's
                                 version removed or renamed, with the file and line
emrac confevolve --apply         rewrite the mechanical ones (renames), after showing each change
emrac confevolve --revert FILE   put back the copy made before the last rewrite of FILE
```

**Tables** are TOML, `[[rule]]` entries: `package`, `since` (the version that removed or renamed
it; a rule applies when the installed version is at least this, by pacman's own version
comparison), `files` (absolute paths or `~/...`), `key`, `kind` (`removed`, `renamed` with `to`, or
`judgement` for a change that needs a person), `note` and an optional `link`. Two sources:
the rules shipped in emrac (`crates/emrac-core/src/confevolve_rules.toml`, only changes that were
checked against the project's own record, each with its link) and the user's own, in
`~/.config/emrac/migrations/*.toml`. A table comes from outside, so it is validated strictly (plain
package and key names, no `=` or spaces in a key, paths absolute or under `~/`, a rename has a
plain `to`).

**The reader** is for the `key = value` family (pacman.conf, Hyprland, many INI-style files): a
setting is a line whose first word is the key, followed by `=`, whitespace or the end of the line;
lines starting with `#` or `;` are comments and are never matched. Comments, blank lines,
indentation and every other byte are kept as they were when a rename is written: only the key's
characters change. Section headers (`[options]`) are not interpreted, so a key is matched in any
section; a rule that must be per-section is not expressible yet and is said so below.

**Detect, then propose.** The default run changes nothing. `--apply` shows, for each file, the
lines that would change (old and new), asks, copies the file to `FILE.emrac-before-confevolve`,
writes the new text beside the file and renames it into place keeping the mode, and records
nothing else. `--revert FILE` restores that copy. A file the user cannot write (everything in
`/etc`) is reported only, with the note that it needs root: emrac does not elevate for this.
`removed` and `judgement` findings are never rewritten: deleting a setting is a decision.

## Shipped rules (the first, checked ones)

| package | since | key | what |
|---|---|---|---|
| pacman | 4.1.0 | `SyncFirst` | removed |
| pacman | 6.0.0 | `TotalDownload` | removed; the total progress bar is always on |

## Staying current with upstream (added after review)

Hand-written rules lag, and asking users to write their own tables leaves the job undone. Two ways
to follow upstream without guessing from release-note prose:

1. **Verifiers** — the program's own check is upstream's statement of what this version no longer
   accepts. A declarative table maps a package to a check command and the config file it reads
   (`Hyprland --verify-config -c FILE` (Hyprland 0.57 reads `hyprland.lua`), `sway -C -c FILE`, `nginx -t -c FILE`, `sshd -t -f FILE`, `pacman-conf --config FILE`; each was seen run, the last three on files with a bad option; a verifier can list `ignore` texts for lines that name the file without being a finding). `confevolve` runs
   it only inside bubblewrap (`--ro-bind / /`, private `/dev`, `--unshare-net`; without `bwrap` the check is skipped and the output says so), with a clean environment, a timeout, output capped, the
   user's own file only, and shows the program's errors verbatim (defanged) with file and line.
   Nothing is rewritten from a verifier's output. A package with no checker (Waybar) uses rules.
2. **A signed rules feed** — the same TOML tables (rules and verifiers), fetched from beside
   `releases.json` (`migrations.toml` and `migrations.toml.asc`) by `confevolve --update` and,
   best-effort, by `self sync`. It is used **only** when `self.signing_key` names a key you trust and
   the detached gpg signature is by that key (the same trust root as release signing, whatever
   `self.require_signature` says). It carries a `serial` that must be positive and never lower than
   the stored one, so an older signed feed cannot be put back. Every rule and verifier is validated as
   strictly as a shipped one, and nothing is stored unless all of it passes. The signature is checked
   again on **every load**, so a stored file changed on disk is not used. Feed rules only report or
   propose; a rewrite is still shown and confirmed. The maintainer builds it with `dev/feed.sh`
   (`build`, `sign FINGERPRINT`): the shipped table plus a serial one higher. Drafting rules from
   upstream releases by a scheduled job, with a human approving each one, is **not built**.

Rules and verifiers keep the earlier limits: declarative, validated strictly, no scripting.

## Not done

- A parser per format beyond `key = value` lines (JSONC for Waybar, TOML, nginx blocks).
- Section-aware rules, and value changes (`old = true` becoming `[new] enabled = true`).
- Recording a rewrite in the transaction history so `undo` reverts it (the copy and `--revert` are
  what exists); a signed feed of tables.
- Hyprland, Sway and Waybar rules: not shipped, because their breaking changes could not be checked
  against the projects' own notes in this slice. Anyone can add them as a user table.

## Tests

Unit: the table parse and every validation; the version test (a rule applies at and above `since`,
not below); the reader (comments skipped, exact key, `=` and no-`=` forms, indentation, a longer key
that merely starts with the same letters is not matched); a rename that keeps every other byte and
line ending; findings for several files; a package that is not installed gives none. CLI: a user
table over a temp file is detected; `--apply` renames and writes the copy; `--revert` restores it;
a removed key is reported and the file is left alone. Real run on this machine with a throwaway
HOME and a user table.
