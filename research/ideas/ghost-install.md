# Ghost install: try a package without installing it (`emrac ghost <pkg>`)

Recorded 2026-12-13 from a written proposal. The core mechanism was **tested** on this
machine. An **idea**, not a decision.

## What is proposed

`emrac ghost <pkg>` unpacks a package into an OverlayFS, in a user and mount namespace, and
opens an interactive shell where the package appears installed (`/usr/bin/<tool>` works), then
disappears when the shell exits: no change to `/`, `/var/lib/pacman` or the pacman database.
Unlike a container or VM it keeps the current directory, the Wayland and X11 sockets and the
user's environment. The proposal says the unpacked package lives on tmpfs.

## Tested here

With bubblewrap 0.13.1 (already an emrac dependency):

```sh
bwrap --dev-bind / / --overlay-src /usr --overlay-src <pkgroot>/usr --tmp-overlay /usr sh
```

- A program that exists only in `<pkgroot>/usr/bin` ran from `PATH` inside; host `/usr` stayed
  visible; the user, uid and working directory were the same as outside.
- Afterwards the host had no trace of it (`command -v` found nothing; the pacman database was
  untouched). Both orderings of the layers worked, but the test used disjoint files, so which
  layer **wins on a conflict** was not tested.
- A first test with plain `unshare --user --map-user=<uid> --mount` and a hand-run `mount`
  failed ("must be superuser"): after the user namespace is created and a non-root program is
  executed, the process has no capability to mount. A tool must mount before it executes the
  shell, which is what bubblewrap does. Mounting overlayfs inside a user namespace also needs
  Linux 5.11 or newer and the `userxattr` option (from the documentation of the existing tool
  `try`, below); this machine runs 7.3.

So the mechanism is sound and needs no new dependency or root.

## Prior art

- **`binpash/try`** (seen in search results): runs a command inside an overlayfs and a
  namespace and lets you inspect or discard its effects before committing them to the real
  system; it relies on the same kernel features. It does not unpack packages.
- `pacman --root` into a scratch directory, `pacstrap`, `nix shell` and `systemd-sysext`
  solve neighbouring problems (a second root, a temporary environment, an overlay on `/usr`);
  the last two were not in the search results.

What is new is the combination with a pacman package and the user's live session.

## What the proposal leaves out

1. **Dependencies.** A package alone does not run; its dependencies must be installed or also
   unpacked. The plan emrac already makes (which dependencies are missing) says exactly which
   to unpack too. For a large closure (`texlive`, `cuda`) that can be many gigabytes.
2. **RAM.** "tmpfs-backed" is right for the *upper* layer (what the session writes), but the
   unpacked package should sit on disk (a cache directory, deleted on exit), or `texlive` would
   fill memory.
3. **Other trees.** Packages put files in `/etc`, `/opt`, `/var` and `/usr`; each needs its own
   overlay, and `/etc` changes should stay inside it.
4. **Post-install work does not happen.** pacman hooks and scriptlets (the `ldconfig` cache,
   icon and desktop-file caches, `glib-compile-schemas`, font caches, `systemd-sysusers`) are
   what make some packages usable. New shared libraries are not found without an updated
   `ld.so.cache`; emrac could run the relevant hooks *inside* the namespace.
5. **Privilege.** Setuid files and files owned by other users do not behave inside a user
   namespace, and the package's services, users and groups do not exist. It is for trying a
   program, not a system service.
6. **Untrusted code.** An AUR package's files are not run during `ghost`, only unpacked, but
   its program is then run with the user's full session access (home, display, `~/.ssh`). The
   audit, the review and the sandbox rules for building still apply; running it is the risk.
   A stricter variant would also drop network and home access, which loses the main benefit.

## How it fits emrac

It reuses the plan, the package files in the cache (or a download), the bubblewrap code and
the "never modify the host" rule. It adds no recorded transaction: nothing is installed, so
nothing goes into the history or the ledger; if it should be logged, as "tried, not
installed", that is a decision. For AUR packages it needs the build to have happened first
(built in the sandbox, then ghosted), which is itself the expensive part.

## Open questions

- Which layer wins when the package and the host have the same path? (Test it.)
- Do the hooks that matter run well inside the namespace, and which should be skipped?
- Should `emrac ghost` refuse packages with setuid files or system services, or just warn?
