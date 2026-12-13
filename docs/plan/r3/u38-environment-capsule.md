# Slice u38 (after r3) — `emrac capsule`: an environment you can hand to someone

Idea note: [`research/ideas/capsule.md`](../../../research/ideas/capsule.md). Tested there: an ordinary
user can install a package into a private root with plain `pacman` inside a bubblewrap user namespace,
and the host's pacman database is untouched. This slice makes that a command, with a recipe file.

## What it does

```
emrac capsule create FILE PKG...      write a recipe: these packages, as installed, and what they need
emrac capsule show   FILE             what a recipe holds and which of its checksums are known
emrac capsule enter  FILE [-- CMD]    build the private root if there is none, open a shell (or CMD) in it
emrac capsule rm     FILE             forget the root that was built for a recipe
```

**The recipe** (`FILE`, TOML, `format = 1`) holds the architecture, the date, and for each package its
name, exact version, repository and, when known, the SHA-256 of its package file. No paths of the
machine, no flags, no configuration, no secrets: it is meant to be attached to a bug report. Its **id**
is the first 12 hex digits of the SHA-256 of its packages (name, version, checksum), so the same
environment has the same id wherever it is written.

**`create`** takes the packages named, which must be installed and from an official repository, and
every installed package they need, transitively (`filesystem`, `glibc`, ... come with them). AUR
packages and package files are refused with a note: they go through `bundle`. A checksum is recorded
when it is known without fetching anything: the sync database's, when the repository still offers that
exact version, or the SHA-256 of a file already in a cache; otherwise it is left out and `show` says so.

**`enter`**:
1. validates the recipe strictly (the format number, the architecture is the host's, every name and
   version is plain text of the characters a package name or version may have, no duplicates): a recipe
   comes from someone else;
2. shows what it will do and asks (`--yes` skips the question); a capsule from another person runs
   *their* choice of packages, so it is shown first, every package with its repository;
3. builds the root unless `~/.cache/emrac/capsules/<id>/root` is already complete: each package file as
   `ghost` gets it (cache, else downloaded; signature checked with `pacman-key`; the recipe's SHA-256
   checked when it has one), then one `pacman -U` of all of them into the private root inside
   `bwrap --unshare-user --uid 0 --gid 0`, with `--noscriptlet`, an empty hook directory and a
   configuration with `SigLevel = Never` (everything was verified before). A failed build removes the
   half-built root; a finished one has a marker file;
4. opens the shell in `bwrap --unshare-user --uid 0 --gid 0 --unshare-pid --bind ROOT / --dev /dev --proc
   /proc --tmpfs /tmp`, with **no network** (`--net` allows it, and brings the host's `resolv.conf`),
   **no home directory**, and the current directory at `/work`, read-only (`--rw` writes). The shell is
   the capsule's `bash`, else `sh`; a capsule with neither needs a command after `--`.

## Not done (and said so in the output where it matters)

- From-source flags and `config.toml` overrides are **not** in the recipe yet: the idea note named
  them, and they need rules for what is part of an environment that this first version does not
  settle. A capsule is the packages.
- AUR packages (through `bundle` later).
- Hooks and scriptlets are not run in the root (as in `ghost`): no `ldconfig` cache, no
  certificate bundle generation, no `glib` schemas. Programs that need those may not work.
- Sharing the root between recipes, and the size of what is kept: `capsule rm` removes one.

## Tests

The recipe: a round trip, a stable id (same packages in another order are the same id; a changed
version or checksum is another), and every validation (a bad format number, another architecture, a
path or a space in a name or version, an empty list, a duplicate). The closure: a small graph of
installed packages with a shared dependency and a cycle is walked once each, in a stable order. The
command lines: `pacman -U` (the private root, the dbpath inside it, no scriptlets, the empty hook
directory, the files) and the shell (no network by default, the current directory read-only, no
home, `--net` and `--rw` changing exactly that). The CLI: `create` of an installed package writes a
recipe that `show` reads; an uninstalled package and a bad recipe are refused. A real run on this
machine: a small recipe, entered with no network, runs a program from the private root and sees no
home directory; the host's pacman database and history are unchanged.
