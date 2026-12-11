# Slice u27 (after r3) — `emrac status`

`ideas.md` and `additions.md` A20. A git status for the system: what needs your attention, in a few lines,
without waiting for `doctor`. Read only, no root, no network: it reads what emrac and pacman already keep.

```
emrac status            # what needs attention (what is fine is left out)
emrac status --all      # every line, fine or not
emrac status --short    # one line for a prompt or a bar; nothing at all when all is well
```

```
emrac status
  packages  12 behind (the databases were synced 2 days ago)
  news      2 unread, 1 critical
  held      2 packages (1 hold has run out)
  source    1 rebuild waiting: sl
  orphans   3 (14.2 MiB)
  .pacnew   2 files in /etc
  reboot    linux-zen 6.12.1 is installed, you are running 6.11.4
  last upgrade 2026-10-20 (3 days ago)

emrac status --short
up:12 news:2! held:2 rebuild:1 orphans:3 pacnew:2 reboot
```

## What each line rests on

| Line | From | Attention when |
|---|---|---|
| packages | the installed packages a repository has a newer version of, counted as `pacman -Qu` counts them (no transaction is prepared, so it takes about a quarter of a second; a package that a replacement or a conflict would change is not seen). The databases are as they are, not synced: no network. The age of the newest database is said, and over 7 days is flagged: the number is then of the past | more than 0 behind, or the databases are old |
| news | the cached Arch news and the time you last read it (`emrac news`); the cache's age is said when it is over two days | any unread; critical ones are counted apart |
| held | `pin`: active holds, and holds past their expiry | any hold (a hold is a partial upgrade you chose), expired ones in particular |
| source | the source-build policy (`from-source`): rebuilds waiting, or why the record cannot be read | any waiting, or an unreadable record |
| orphans | packages installed as dependencies that nothing needs | any |
| .pacnew | `.pacnew` and `.pacsave` files under `/etc` | any |
| reboot | the running kernel against the installed ones, the same reading the report after an upgrade uses | a newer kernel of the same kind is installed, or the running kernel's modules are gone |
| interrupted | the journal: a transaction that was cut off | it was |
| last upgrade | the history | never attention; it is context |

## `--short`

For `PS1`, a status bar or a login banner. One line of `key:count` words, only for what needs attention, in a fixed
order; a `!` after the number when it is urgent (critical news, a cut-off transaction, an unreadable policy record).
`reboot` and `cut-off` have no number. Empty output and exit 0 when all is well, so `$(emrac status --short)` can be
tested for emptiness. Never prints a colour or a verb.

## Exit code

Always 0 on success: a status is information, `doctor` is the check that fails. `--json` gives the rows with
`key`, `text`, `attention` and the numbers behind them.

## Decisions

- **Local only.** A status that waits for a network is not a status. The databases' age is part of the answer so the
  number is not trusted further than it should be; `emrac upgrade --dry-run` and `emrac doctor --online` are the
  fresh ones.
- **Left out on purpose:** strays (a scan of `/usr` takes seconds; `emrac strays`), failed units, disk space and the
  history chain (all `doctor`'s). A prompt must not be slow.
- **No notifications here.** A desktop notification or a webhook when a long build ends needs a decision about what
  runs on emrac's behalf; that is a later slice, not hidden in this one.

## Not here

Drift from a machine manifest (there is none yet); jobs and the build queue (`SPEC.md` uses the word `status` for
them; they come with the queue).

## Design

`emrac-core/src/status.rs` (pure, tested): `Facts`, `rows`, `short`, `Row`. `Sources::status_facts` reads the facts.
`commands/status.rs` prints and handles `--short` and `--json`.

## Verification

Unit tests of the rows (each line, flagged and not), of `--short` (order, `!`, empty), of the wording of ages; an
e2e suite `dev/e2e/status.sh` against a real pacman (a package behind, an orphan, a `.pacnew`, a pin, news).
