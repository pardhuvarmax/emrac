# pacman 7 and what changed under emrac

Researched 2026-12-13. Labels: **[read]**, **[snippet]**, **[blocked]** as in
[`aur-incident-2026-06.md`](./aur-incident-2026-06.md); sources in
[`../sources.md`](../sources.md). The pacman NEWS file and the pacman-dev mailing list
both refused automated access, so the release notes themselves were **not** read.

## pacman 7.0.0 **[read]** (Arch news, 2024-09-14, Morten Linderud)

"Manual intervention for pacman 7.0.0 and local repositories required."

- "pacman has added support for downloading packages as a separate user with dropped
  privileges." The page does not name the config option and does not use the word
  "sandbox".
- **Local repositories:** the download user may not be able to read the files, so the
  repo's files and folder must belong to the `alpm` group, and the folders need the
  executable bit: `chown :alpm -R /path/to/local/repo`.
- **Merge the `.pacnew` files** to get the new default.
- **Checksums for git sources:** pacman improved checksum stability for git repositories
  that use `.gitattributes`; this "might require a one-time checksum change for
  PKGBUILDs that use git sources."
- The page says nothing about tools built on libalpm.

Forum posts seen in search results **[snippet]** name the option `DownloadUser = alpm`
and say disabling it fixed the local-repository problem for some people.

## pacman 7.1.x and the sandbox **[snippet]**

A search result (a commit message on the 7.1.x branch, November 2025) says "Provide
generic sandbox status functions" were added, that `alpm_option_set_disable_sandbox()`
was **removed** in favour of variants that switch individual parts of the sandbox on or
off, that the removal was not in the release notes, and that the libalpm soname was
bumped. The 7.1.0 tag is reported around 1 November 2025. None of this was read from
the source; check the NEWS file (or a local clone of pacman's git) before relying on it.

## What emrac sees today

- This machine runs `libalpm 16.0.1` (shown by `emrac emracf`; the local studies were
  done against `libalpm.so.16.0.1`, pacman 7.1.0.r9.g54d9411-3, see
  [`../alpm-hooks.md`](../alpm-hooks.md) and [`../vercmp.md`](../vercmp.md)).
- emrac uses the Rust crate `alpm` **5.0.2** (with `alpm-sys` 5.0.1) with its `generate`
  feature (`Cargo.lock`, `crates/emrac-core/Cargo.toml`), which builds the bindings from
  the installed headers. A search summary of the crate's documentation says the crate
  supports `libalpm` **15.x.x** **[snippet]**, while emrac builds and runs against 16.
  That does not disagree, because the bindings are generated here, but it is a reason
  to build and run the container tests whenever libalpm's soname moves: a removed or
  changed function shows up as a build error, a changed behaviour does not.
- The `alpm.rs` project (crate `alpm`) describes itself as complete, safe bindings to the
  libalpm API and says it always targets the latest libalpm **[snippet]**. A separate,
  older crate named `alpm-rs` is a different project **[snippet]**.

## What it means for emrac

- **Local repositories and `emrac`'s own caches.** Anything emrac puts where pacman
  installs from (a built AUR package, a bundle, an offline package) is read by pacman's
  download user in the cases where pacman fetches it. The 7.0 note is about local
  *repositories*, but emrac's `bundle` and local-package paths are the same kind of
  thing; a test with `DownloadUser` set on a locally served directory is worth having.
- **The sandbox flag.** A far-future libalpm backend (see
  [`../notes/project-decisions.md`](../notes/project-decisions.md)) would have to
  choose its own sandbox settings now that libalpm exposes them per part; the removed
  function is the kind of change that decides whether a binding still compiles.
- **Git-source checksums** changed once in 7.0: an AUR package with git sources can
  show a changed checksum without a changed recipe. emrac's PKGBUILD review and
  "built from commit" records should not read that as tampering by itself.
