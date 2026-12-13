# Slice u35 (after r3) — `doctor` says whether `undo` would work, before it is needed

A8 of `docs/feats/additions.md` ("Rollback rehearsal"): prove a restore would work before you
need it. The moment you need `emrac undo` is the worst one to find out that the package files
it has to put back are gone.

## What was wrong

`emrac undo` reverses a recorded transaction by installing the old versions again, from the
pacman cache, the AUR build directory, emrac's archive cache or, for official packages, the
repositories and the Arch Linux Archive. When none of those has a file it refuses, and the
only way to learn that was to run it. It happened here, while testing this very slice: the
last transaction was an upgrade of `emrac` from a local package file, the old file had been
deleted after the new one was built, and `emrac rollback --dry-run` answered "can't roll back
— these package files aren't on this machine".

## What it does

`emrac doctor` has a new line, **Undo**, for the newest five committed transactions that can
still be undone:

- **ok** — "the last 5 transactions can still be undone from this machine", with a count of
  those that would first fetch package files;
- **note** — "1 transaction of the last 5 can no longer be undone", with each one and why;
- **warning** — "`emrac undo` would refuse the last transaction, tx-79", with the reason,
  which is the case that matters.

Nothing is run, changed or downloaded, and no network is used (`doctor` is offline unless
`--online`). It appears in `doctor --json` like every check. There is no line when there is
no committed transaction.

## How

`rollback::rehearse(history, last, installed, find_file)` takes the newest `last` committed
transactions that `undo` could still pick (`rollback::candidates`) and runs the planner `undo`
itself uses, `rollback::plan_rollback`, on each, with the same lookups: the installed version and
the package-file search over the cache directories (`Sources::rehearse_undo`). The planner's
answer is turned into a verdict:

| Verdict | Meaning |
|---|---|
| `Ready` | every file it needs is on this machine |
| `NeedsDownload(names)` | official packages whose file is gone: they would be fetched first (the Archive is not asked without the network, so this is "possible", not "checked") |
| `NothingLeft` | none of its packages is still as the transaction left it |
| `Blocked(why)` | `undo` would refuse: files that exist nowhere on this machine, a record from before rollback support, or another refusal the planner gives |

Because the planner is the one `undo` uses, the rehearsal and the real command cannot disagree
about a rule.

### A fix it forced

The first version said "can be undone" for the transaction that the real command refused. The
planner treated every package that is not labelled `aur` as official and asked the Archive for
its old file, but a package installed from a file (`local file`, `local` in the history) came from
no repository either. `rollback::only_on_this_machine` now covers `aur`, `local file` and `local`:
their old file can only be on this machine, so a missing one is a block at once, and the real
`undo` no longer asks the Archive for a package it cannot have.

## Not done

- The Archive is not asked, so an official package whose file is gone is "would fetch", not
  confirmed. `undo --dry-run` asks the Archive and is the way to be sure.
- Nothing keeps a copy of a package installed from a file (`emrac install ./x.pkg.tar.zst`,
  `pacman -U`), so it is the usual cause of a block. Keeping one in emrac's cache on install is
  a possible next step; it is not done here.
- Only the newest five are rehearsed, to keep `doctor` fast; `emrac rollback tx-N --dry-run`
  answers for any.

## Tests

The rehearsal: ready when the old files are here; needs a download for an official package whose
file is gone; blocked for an AUR package and for a package from a file; nothing left when
the package has moved on; a record from before rollback support; the newest candidates only,
failed ones and already reversed ones left out (7). The planner never asks the Archive about a
package from a file (1), and a rehearsal blocks one whose old file is gone (1). `doctor`: ok with
a download count, a warning when the newest is blocked, a note for an older one, and no line with
no transactions (4). Run on the real history: the line agrees with `emrac rollback --dry-run`.
