# Slice u31 (after r3) — `emrac status` that a prompt can afford

`emrac perfmark` (u30) showed `status --short` taking exactly what full `status` took: 235 ms and 70 MiB, for a line
a prompt prints on every command. This slice makes it a few milliseconds.

| | Before | After |
|---|---|---|
| `status --short`, nothing changed in pacman | 245 ms, 70 MiB | 5 ms of emrac's own time, 8 ms in all, 21 MiB |
| `status` (all rows) | 245 ms, 71 MiB | the same: it asks for the same two answers |
| `status --short`, pacman changed its databases | 245 ms | 165 ms (cold, once) |
| `orphans` | 119 ms | 23 ms |

## Where the time went

A profile of the gathering: **104 ms** for the packages behind (libalpm loads every sync database, then each
installed package is looked up), **103 ms** for the orphans (libalpm's `required_by()` searches every installed package
for each one it is asked about, so it is quadratic), and **2 ms** for everything else together (news, holds, rebuilds,
`.pacnew`, reboot, a cut-off transaction). The two libalpm answers are all of the cost and all of the memory.

## What was done

1. **The two libalpm answers are kept** (`~/.cache/emrac/status.json`) with a fingerprint of what they are read from:
   the name, time and size of each sync database, the local database directory's time (a package added or removed
   changes it) and the newest `desc` in it (a changed install reason rewrites one), the emrac version and the
   database path. Reading the fingerprint is a few milliseconds. When it is the same, the answers are used.
2. **No libalpm handle is opened on a hit.** `status` is answered before `Sources` is built (as `config` and the
   Arch news already are), so no `pacman-conf` is run and no library is loaded: 21 MiB, the size of emrac itself.
3. **Orphans in one pass:** what each package provides, then who needs it, instead of `required_by()` per package. The
   list is the same as libalpm's (checked against the installed 0.3.0-63 on a real system: byte for byte). A
   dependency on a version that nothing installed satisfies counts as satisfied by name, which can only make fewer
   orphans, never a wrong removal suggestion.

## What the cache must never do

Be stale. Anything pacman does that changes the answers changes the fingerprint: `-Sy` (a sync database), `-S`, `-R`,
`-U` (the local database), `-D --asdeps` (a `desc`). A cache that cannot be read or written only means libalpm is
asked again; a cache from another emrac version or another database path is not used. `dev/e2e/status.sh` checks that an
orphan removed by pacman is gone from the very next run and that `status --short` stays under 150 ms while nothing
changes, using `emrac perfmark` itself.

## Not here

The cold path still loads every sync database to count what is behind (about 100 ms). Reading only the version of each
package from the database archives without building libalpm's structures, or counting in a background refresh after
`pacman -Sy`, are the next steps if that matters.

## Verification

Six unit tests of the cache (kept while the databases are the same; stale after a new sync database, a new package
and a changed reason; not used for another path or a broken file; a trailing slash on the path is the same place; the age
of the databases); `dev/e2e/status.sh`, 20 checks against a real pacman, three of them new.
