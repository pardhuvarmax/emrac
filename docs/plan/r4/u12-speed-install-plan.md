# Slice u12 (after r4) — speed: the install plan from 1.7 s to 0.3 s

Asked: is emrac fast, and how to make it faster? Measured first (release build, this machine, offline,
median of 15, a warm configuration cache): `emrac search` 127 ms and `info` 121 ms against `pacman`'s 143 and
135, but `emrac install --dry-run ripgrep` 1 721 ms against `pacman -S --print`'s 142.

## Where the time went (`strace -ttt` over the run)

| What | Time |
|---|---|
| `pacman -S ripgrep --print` (names of what would be installed) | 0.46 s |
| `pacman -Su --print` (the partial-upgrade check), run **twice**, the same command | 0.8 s each |
| the rest (reading the databases, five `df`, the checks) | about 0.1 s |

The two `-Su --print` runs were for "everything pending" and "everything pending except the pins"; with no
pins they are the same list. Each pacman run also starts, runs a keyring check (seven `gpg` processes), reads
every database again and works out the whole transaction. On this machine a transaction that upgrades one
very large package (a 590 MB cloud SDK) also reads its file list, about 0.5 s, only to be counted.

## What changed

1. **The partial-upgrade check no longer asks pacman.** It needs the *names of installed packages that have
   a newer version*, nothing about dependencies. `AlpmBackend::pending_upgrade_names` compares the installed
   version with the repositories' in this process (a few milliseconds), leaving out `IgnorePkg`,
   `IgnoreGroup` and the pins, as `-Su` does. Without pins it is asked once.
2. **The install plan reads its package list from the simulation it was running anyway.** The names
   `pacman -S --print` printed came from libalpm; the simulation that finds the removals is the same libalpm
   call. It now runs first and its list (`Simulation::adds`) is used; if libalpm cannot resolve a name (a
   group, `repo/name`) or reports any error, pacman is asked as before and words the failure as before.

## Checked

- 9 commands (`install` of one, three, a group-like, a conflicting-provider, a missing package, a lib32
  package, with `--json`; `upgrade --dry-run`) give **byte-identical output** before and after, run against
  a build of the previous commit.
- A test, `pending_upgrade_names_agree_with_pacman_on_this_machine`, asserts the new list equals
  `pacman -Su --print`'s, with and without a package held back; it skips itself where there is no Arch
  machine to ask.
- Result: `install --dry-run ripgrep` 1 721 ms → 290 ms (-83 %); three packages 287 ms; `upgrade --dry-run`
  2 063 ms → 1 417 ms.

## Not done

`upgrade --dry-run` still runs `pacman -Su --print` once for the names it plans and displays; replacing it
changes the order packages are listed in, so it is a separate decision. The `df` calls, the repeated
`pacman-conf` file reads and the two sync-database loads (one per libalpm handle) are what is left of the
0.3 s. `perfmark` does not yet measure `install --dry-run`.
