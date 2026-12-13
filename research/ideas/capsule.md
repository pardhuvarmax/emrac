# Reproducible environment capsules (`emrac capsule`)

Recorded 2026-12-13 from a written proposal. The central mechanism was **tested** here. An
**idea**, not a decision.

## What is proposed

`emrac capsule create` captures a minimal, deterministic recipe of the exact package
versions, the from-source flags and the `config.toml` overrides, and can open an isolated
shell (bubblewrap or `systemd-nspawn`) matching that state, without touching the host. Uses:
reproduce a bug report, test an AUR PKGBUILD fix, hand a clean build environment to someone
for a project. "A lightweight reproducible dev/test environment without Docker images."

## What exists, and what exists elsewhere

- **In emrac already:** `snapshot` / `restore` (named restore points of the installed
  package *set*), `export` / `import`, `bundle` (a machine's package set together with its
  offline packages), a bubblewrap sandbox for builds, `rollback` that fetches old versions
  from the Arch Linux Archive, and the build-time records.
- **`repro-env`** (kpcyrd, the author of rebuilderd): described by its maintainer as
  "Cargo.toml/Cargo.lock but for GNU/Linux build environments". A `repro-env.toml` describes
  the environment, `repro-env.lock` records the resolved one with exact versions, transitive
  dependencies and package checksums, and `repro-env build` runs a command in it, in a
  user-namespace container run with podman, with the current directory mounted at `/build`.
  Packaged for Arch and Debian; release 0.4.5 was announced in August 2026 (search results,
  not read in detail; how it fetches Arch packages was not confirmed).
- **Others (from the search results and from general knowledge):** `systemd-nspawn`
  (its man page says full functionality needs privileges), `pacstrap` and `devtools`
  (`mkarchroot`), Distrobox (needs Podman or Docker underneath), Nix and Guix shells.

So the idea is not unprecedented; the openings are that it would sit **inside the package
manager the user already trusts**, reuse its history, bundles and Archive access, and need no
container runtime.

## Tested: a package root without root

A single package, from the local cache, installed by an ordinary user with plain `pacman`
inside a bubblewrap user namespace:

```sh
bwrap --unshare-user --uid 0 --gid 0 --dev-bind / / \
  pacman --config <conf with SigLevel = Never> -r <private-root> \
         --dbpath <private-root>/var/lib/pacman --noscriptlet --noconfirm -Udd <package>   # -dd: no dependency checks, for this test only
```

- pacman ran without complaining about privileges, installed 40 files and wrote its own local
  database entry under the private root; the files belong to the ordinary user as seen from the
  host; the **host's** pacman database and installed packages were untouched.
- Without `-dd` pacman correctly refused (the private root's database was empty, so the
  dependencies were "unsatisfied"): a capsule has to install its whole closure, in order.
- **Not tested:** installing with scriptlets and hooks (`--noscriptlet` was used);
  downloading from a repository inside the namespace (pacman 7's download user and sandbox may
  not work there); signature checking with a private keyring; a closure of hundreds of packages.
  The "run a shell in it" step was not tested either (a test that tried it failed for an unrelated
  reason: it tried to create a directory under `/opt` as an ordinary user).

The result matters: **no `systemd-nspawn`, no root and no container runtime** appear to be
needed to build the root. bubblewrap is already an emrac dependency.

## Design questions the proposal leaves open

1. **What is "the exact state"?** A package-version list is cheap (`snapshot`, `export`). The
   rest is not: the *from-source flags* need the `.BUILDINFO`-style facts (see
   [`build-witnesses.md`](./build-witnesses.md)); `config.toml` overrides need a rule for
   which keys are part of an environment (paths and credentials must not be).
2. **Where the packages come from.** Old versions from the Arch Linux Archive (emrac already
   does this for rollback); AUR packages from the built packages in `bundle`, because an AUR
   source tree changes. A capsule that rebuilds AUR packages is not reproducible; one that
   carries them is large.
3. **Size and sharing.** A full toolchain closure is hundreds of megabytes to gigabytes. The
   capsule file should be a *recipe plus checksums* (like a lock file) and fetch from the
   Archive and the user's cache; a self-contained bundle is a separate choice.
4. **What "isolated" allows.** Network on or off, access to the home directory, GPU and
   display sockets (see [`ghost-install.md`](./ghost-install.md) and
   [`gpu-compute.md`](./gpu-compute.md)): each is a decision, defaulting to the safe one.
5. **Trust of a received capsule.** A capsule from someone else lists packages and flags to
   build; opening one is running their choices. It should pass through the same audit and
   confirmation as an AUR build, and be shown before anything is fetched.
6. **Hooks and scriptlets.** Many packages need their post-install steps (the `ldconfig` cache,
   `glib-compile-schemas`, font caches, `ca-certificates`) to work; in a private root they run in
   the namespace or not at all. Untested.

## A smaller path

1. `emrac capsule create` writes a **lock-file recipe** from a snapshot: package names,
   exact versions, checksums, the architecture, and a recorded list of flags, with no secrets.
2. `emrac capsule enter` builds the root (rootless, as tested), fetches from the cache or the
   Archive, and opens a shell with a read-only view of the project directory.
3. Only official packages at first; AUR packages through `bundle`.
4. Reproducing a bug report is the first use: a capsule attached to an issue, entered with
   the network off.

## Open questions

- Does pacman's download user work inside the namespace, or should emrac fetch the files
  itself and install with `-U` (as in the test)?
- How are scriptlets and hooks handled, and which are skipped?
- Is `capsule` a separate command, or a mode of `snapshot` / `restore` / `bundle`?
