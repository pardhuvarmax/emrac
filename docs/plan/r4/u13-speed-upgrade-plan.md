# Slice u13 (after r4) — speed: the upgrade plan, and `perfmark` measures plans

u12 took the install plan from 1.7 s to 0.3 s. The same trace on `upgrade --dry-run` (1.4 s) showed one
`pacman -Su --print` (about 0.8 s) that prints the names to upgrade, followed by the libalpm simulation
that finds what the upgrade would remove: the same transaction worked out twice.

## What changed

1. **One libalpm run gives both.** `plan_full_upgrade` runs the simulation first and takes the names from
   it (`Simulation::adds`: what pacman prints with `--print`, in the same order, because pacman prints
   libalpm's own list), then attaches the removals from the same result. If libalpm cannot prepare the
   transaction, pacman is asked as before and words the failure.
2. **The handle now knows `IgnorePkg` and `IgnoreGroup`** from pacman.conf, as `pacman -Su` does. The
   simulation did not, so a package held back in pacman.conf would have been planned for an upgrade the
   real run would skip. (It also makes the removal prediction match what pacman will do.)
3. **What the pins hold back** is read from the versions in the databases (`pending_upgrade_names`, from
   u12) instead of a second `pacman -Su --print` without the pins.
4. **`perfmark` measures plans.** `install --dry-run` and `upgrade --dry-run` are reads and are allowed
   (a plan, never `--yes`, never `remove`), run offline, and are in its standard set (`upgrade` with
   `--full`), so a speed pass has numbers to compare with `--save` and `--against`.

## Checked

- Output **byte-identical** to the previous commit's build on five `upgrade --dry-run` runs: plain,
  `--json`, with a pending package pinned, with a package that has no upgrade pinned, with both pinned.
- A test (it skips itself where there is no Arch machine) asserts that the simulation's list equals
  `pacman -Su --print`'s, name for name and in order.
- Result: `upgrade --dry-run` 1 412 ms → 795 ms. The rest is libalpm preparing the transaction, which on
  this machine reads the file list of one very large package waiting to be upgraded (about 0.5 s).

## Not done

The online path (a freshly synced throwaway database) uses the same code with the database path set; it
was not compared byte for byte, because the comparison needs the network and a moving mirror.
