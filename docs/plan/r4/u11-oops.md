# Slice u11 (after r4) — `emrac oops`: fix what just failed, and run it again

The second half of `thefuck`: the typo is handled by u9; the other everyday slips are a stale lock
file, a mirror that fails, a signing key that is out of date, a package name that moved. When an emrac
command fails, emrac keeps what it was and why; `emrac oops` reads that,
says what it thinks went wrong, offers the fix, and runs the original command again.

## What is kept

`~/.local/share/emrac/last-failure.json`: the arguments as typed, the error message (capped), the
package names reported as not found and where they were looked for, the time. Written when a command
ends with an error; removed when `oops` has dealt with it. Not written for `oops`, `find`, or a clap
usage error (u9 handles those). Nothing is sent anywhere.

## The rules (a pure function of the record, the lock state and the package names)

| Failure said | Diagnosis | What `oops` offers |
|---|---|---|
| unable to lock database / `db.lck` | no pacman runs, the file is left over | remove `/var/lib/pacman/db.lck` with `sudo`, **after checking again that no pacman runs**, then run again |
| the same, pacman runs | another package manager is working | nothing to fix: wait, then run again |
| the same, the lock is gone | it was cleared meanwhile | run again |
| a package was not found | a near name exists | run again with that name |
| failed retrieving file / 404 / could not resolve host / timed out | a mirror or the network | say so, point at `emrac mirrors`; run again |
| invalid or corrupted package (PGP signature) / unknown trust / keyring | the signing keys here are out of date | advice only (`emrac doctor`, the keyring); nothing is changed |

Advice is shown, never run. Only two things are ever done for the person: remove a verified-stale lock
file, and run the same command again.

## Rules that keep it safe

- **Every action is asked about** (`[Y/n]`); with `--dry-run` nothing is run.
- **Running again drops approvals.** `--yes` and `--expect-plan` are removed from the arguments before
  the re-run, so the command asks again, against the world as it is now: a fix may have changed the plan.
- The lock is removed only if, at that moment, the file exists and no pacman process runs. Otherwise
  nothing is removed.
- A record older than a day is shown but not acted on ("that was a day ago; run it yourself").
- No guessing beyond the table: when no rule matches, it prints what it kept and says so.

## Not in this slice

Fixes that would change packages or keys by themselves (refreshing the keyring, ranking mirrors, a
partial-upgrade repair): they are advice here, and `doctor` already owns the checks.
