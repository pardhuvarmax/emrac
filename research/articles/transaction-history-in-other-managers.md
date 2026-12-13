# Transaction history and rollback in other package managers

Researched 2026-12-13. Verification labels as in
[`aur-incident-2026-06.md`](./aur-incident-2026-06.md): **[read]**, **[snippet]**,
**[blocked]**; sources in [`../sources.md`](../sources.md).

The question: emrac records every transaction and can `undo` / `redo` / `rollback`
(and `restore` a snapshot). How do others do the same, and what could emrac take from
them?

## dnf5 `history` **[read]** (`dnf5-history(8)`, latest docs)

Synopsis: `dnf5 history <subcommand> [options] [<transaction-spec>]`.

| Subcommand | Meaning (the page's words) |
|---|---|
| `list` | "List info about recorded transactions"; no spec means all of them |
| `info` | "Print details about specific transactions"; no spec means the last one |
| `undo` | "Revert all actions from the specified transaction" (exactly one spec) |
| `redo` | "Repeat the specified transaction"; "useful to finish interrupted transactions"; it overrides the reason of packages already installed |
| `rollback` | "Undo all transactions performed after the specified transaction" |
| `store` | "Store the transaction into a directory" (the last one by default) |

- **History only works for transactions recorded while the `history_record`
  configuration option was on.** The page does not say its default.
- Specs look like `last`, `last-1`, and ranges `4..8`.
- Options on `list`/`info`: `--reverse`, `--contains-pkgs=NAME,...` (globs allowed),
  `--json`. On `undo`/`rollback`/`redo`: `--skip-unavailable`, `--offline` (store the
  transaction to be performed offline), `--transient` (bootc systems only), and
  `--store=PATH` ("Store the current transaction in a directory ... instead of running
  it", to be run by `replay`). On `undo`/`rollback`: `--ignore-extras` (packages pulled
  into the transaction are warnings, not errors) and `--ignore-installed` (mismatches
  between installed and stored packages are warnings; "can result in an empty
  transaction").
- `list --json` fields: `id`, `command_line`, `start_time`, `end_time`, `user_id`,
  `status`, `releasever`, `altered_count`, `actions`. `info --json` adds
  `rpmdb_version_begin`/`_end`, `user_name`, `description`, `comment`, and per-package
  `nevra`, `action`, `reason`, `repository`.
- The `Action(s)` column uses letters: I install, U upgrade, D downgrade, R reinstall,
  E erase, O obsolete, C reason change.
- Not on the page: where the history is stored, how long it is kept, what happens when
  undoing something already undone.

Known weaknesses, from search results only **[snippet]**: a Red Hat bug report says
that with the older `dnf`, repeating `history rollback <id>` removed a package it should
have left alone; and Red Hat's RHEL 10 guide says downgrading RHEL system packages with
`history undo` / `history rollback` is **not supported**.

A different route, also **[snippet]**: the `dnf5-txnupd` plugin runs every transaction
inside a new btrfs snapshot made with `tukit`, so rollback restores a snapshot instead of
reversing a transaction.

## Nix profiles **[read]** (Nix 2.22 manual, "Profiles")

- Every package lives at a unique store path whose name carries a hash of all its
  inputs, so a new version never overwrites the old.
- A **user environment** is itself a store path holding symlinks to the active packages.
  Each `nix-env` operation makes a new one, linked as a numbered **generation**
  (`default-42-link`, `default-43-link`). `default` is "a symlink that points to the
  current generation".
- **The switch is one atomic symlink change**: "the `default` symlink is made to point at
  the new generation. This last step is atomic on Unix, which explains how we can do
  atomic upgrades."
- `nix-env --rollback` points the current link at the previous generation;
  `--switch-generation N` goes to a specific one, forward or back; `--list-generations`
  lists them.
- Not on the page: how old generations are deleted (the command reference has it),
  and garbage collection.

Search results add **[snippet]** that NixOS keeps old *system* generations in the boot
menu and that `nixos-rebuild switch --rollback` rolls the whole system back.

## snap-pac **[snippet]**

Pacman hooks that have `snapper` take a pre and post btrfs snapshot around each pacman
transaction; `SNAP_PAC_SKIP=y` skips it for one command. Its man page warns that rolling
back an upgrade and then installing packages can leave a **partial upgrade**, which Arch
does not support.

## What this says about emrac's design

- emrac's rollback is **transaction-level** (it re-applies package files from caches
  and the Arch Linux Archive and checks the current state first), like dnf5, not
  **state-level** like Nix generations or a snapshot. The price of the transaction
  route is visible today: `emrac rollback --dry-run` refuses when the package files are
  gone from the caches. The strength is that it needs no snapshot-capable filesystem (not tested here on other filesystems).
- dnf5's own caveats (the same transaction undone twice; unsupported on system
  packages) are the cases emrac's "the current state is checked first" step is for.
- The partial-upgrade warning on snap-pac names a hazard that emrac's pre-flight
  "Partial upgrade" check also looks for (seen on `install` and `upgrade` plans); whether
  a rollback runs the same check was not checked here.

Ideas that come out of this are collected in
[`../ideas/ideas-from-research.md`](../ideas/ideas-from-research.md).
