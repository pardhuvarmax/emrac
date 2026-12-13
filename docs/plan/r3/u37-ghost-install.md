# Slice u37 (after r3) — `emrac ghost`: try a package without installing it

Idea note: [`research/ideas/ghost-install.md`](../../../research/ideas/ghost-install.md). The
mechanism was tested there with bubblewrap; this slice turns it into a command and fills in what the
note said the proposal left out.

## What it does

`emrac ghost PKG... [-- COMMAND ARGS...]` opens a shell (or runs the command) in which the package and
its missing dependencies appear installed, and leaves nothing behind when it ends.

1. **Plan.** The same plan `install` makes (`plan_install`): the packages and the dependencies that are
   not installed. Official packages only: an AUR package or a package file is refused (`build` and
   `install` are for those), and so is a plan with nothing to add ("already installed").
2. **Files.** Each package file comes from a pacman cache or emrac's archive cache, else from the
   mirror or the Arch Linux Archive into emrac's cache, no root (`locate_remote`, as `benchmark
   --against-official` does). A file that was downloaded must have its signature, and every file
   that has one beside it is checked with `pacman-key --verify SIG FILE` (exit status 0 only for a
   good signature of the pacman keyring; a wrong or tampered file gives 1). A downloaded file without
   a signature is refused. A file in a pacman cache without a signature is accepted: pacman checked it
   when it fetched it.
3. **Unpack** into `~/.cache/emrac/ghost/<pid>/` on disk, not tmpfs (a big package such as `texlive`
   would fill memory), without the package's own metadata files (`.PKGINFO`, `.BUILDINFO`, `.MTREE`,
   `.INSTALL`, `.CHANGELOG`). The directory is removed when the command ends, however it ends.
4. **Run** `bwrap --dev-bind / / --overlay-src /usr --overlay-src <unpacked>/usr --tmp-overlay /usr ... --
   COMMAND` for each of `/usr`, `/etc` and `/opt` that the packages touch. The unpacked layer is listed
   last, and the later layer wins on a conflict (tested), so a package's file overrides the host's.
   Writes go to a temporary upper layer that vanishes. The shell is the user's `$SHELL`; the current
   directory, home, display sockets and environment are the host's, and `EMRAC_GHOST` is set to the
   package names so a prompt can show it.
5. It shows the plan (packages, download and unpacked sizes) first and asks (`--yes` skips the question).

Nothing is installed or recorded: no pacman database change, no history entry, no ledger entry. The
exit status is the command's.

## What the idea note said was left out, and what is done

| Left out | Here |
|---|---|
| Dependencies | the plan's missing dependencies are unpacked too |
| RAM | unpacked on disk, only the writes are in the temporary layer |
| Other trees | `/usr`, `/etc`, `/opt` each get an overlay when the packages have files there |
| Post-install work | **not run**: no hooks or scriptlets. A new shared library is found without `ldconfig` because the dynamic loader falls back to `/usr/lib` when its cache has no entry; icon, font and schema caches are not rebuilt, so a graphical program may lack icons |
| Privilege | a user namespace: setuid files do not work, and a package's services, users and groups do not exist. For trying a program, not a service |
| Untrusted code | official, signed packages only; the program then runs with the user's whole session (home, display, `~/.ssh`), as any program would |
| Which layer wins | the later one; tested |

## What the real runs showed

- **A program of the same name earlier on `PATH` answers instead.** The first run, `emrac ghost ripgrep
  -- rg --version`, printed `ripgrep 15.2.0` while the ghost held 16.0.0: Homebrew's `rg` is ahead of
  `/usr/bin` on `PATH`, so the lookup never reached the ghost's. So, for a command form, the first word
  is replaced by the ghost's own absolute path (`/usr/bin/rg`) when the packages bring a program of
  that name; in a shell, emrac names each program the ghost brings that something earlier on `PATH`
  hides and says to use `/usr/bin/NAME`.
- **An installed package made a reinstall plan, not an empty one**, so `ghost qrencode` (already
  installed) went ahead. It is refused now: "qrencode is installed already, so there is nothing to try".
- **A shared library the host does not have is found without `ldconfig`.** `emrac ghost libabigail --
  abidiff --version` ran, with `libabigail.so.10` resolved from the overlay although the loader cache
  has no entry for it.
- After every run: the package is not installed, the program is not in `/usr/bin`, the history has no
  new entry, and the scratch directory is gone.

## Not done

- AUR packages and package files (the idea note's later step: build first, then ghost).
- Running the hooks or scriptlets inside the namespace.
- Keeping the unpacked packages between runs.
- A closing note listing what the session changed in the host's view (the upper layer is discarded).

## Tests

Unit (9): the overlay arguments (only the directories that exist, the package layer last), the whole
`bwrap` command (`--dev-bind / /` first, `--` before the command), the shell default, unpacking a
package built on the fly (the executable bit kept, the metadata left out), a file that is not a package,
the scratch directory removed on drop, a wrong signature never verifying, running the ghost's own
program by path, and naming a program that is hidden on `PATH`. CLI (1): no package is a usage error,
an installed package and an unknown one are refused, and nothing is left behind. A real run on this machine: `emrac ghost ripgrep -- rg --version` (and a package
that brings a library the host does not have), after which `rg` is not found, `pacman -Q ripgrep` fails,
the history has no new entry and the scratch directory is gone.
