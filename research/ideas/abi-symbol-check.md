# Symbol-level ABI check before an upgrade (`emrac abisym-check`)

Recorded 2026-12-13 from a written proposal, with prior-art searches and a measurement of
the workload on this machine. An **idea**, not a decision.

## What is proposed

Before pacman commits an upgrade of a shared library (OpenSSL, ICU, LLVM, Python), read the
exported symbols (`.dynsym`) of the incoming package from the cache and compare them with
what every installed **AUR** binary and `~/.local` program imports (its `NEEDED` libraries
and undefined symbols). If a symbol a program uses is gone, rebuild that program in the same
transaction, or warn "before you press Y" which symbol will break. The proposal calls this
unprecedented: existing tools only notice a broken `.so` file name after the fact.

## Prior art (so "unprecedented" does not hold)

- **libabigail's `abipkgdiff`** compares the ABIs of the ELF binaries in two *packages*, old
  first. Without debug information it falls back to ELF symbols alone and reports additions
  and **removals; a removed exported function or variable counts as incompatible.** The exit
  status is non-zero when they differ. (Man pages at man7.org and Debian, and a Red Hat
  developer blog post; seen in search results, not run.)
- From memory, not in those results: libabigail also ships `abicompat`, which checks that a
  *given application* still works against a new version of a library, which is the
  proposal's matching step.
- **emrac already has the soname-level version:** `rebuild --check` and `linkcheck` work from
  what packages *provide* (`libfoo.so=1-64`), and `linkcheck` names programs nobody packaged
  that would lose a library. There is no ELF-reading code and no ELF crate in the project
  today.
- Arch's own `sogrep` and `checkpkg` (devtools) work at the soname level too (from memory).

What *is* new is putting a symbol-level answer **in the upgrade plan**, per installed
program, with the exact symbols named.

## What it would catch, and what it would not

Catches: a library that drops or renames an exported function without changing its soname
(it happens), a program that imports a symbol a new library version no longer has, and a
version-tagged symbol (`GLIBC_2.x`) the new library lacks (`.gnu.version_r` against
`.gnu.version_d`).

Does **not** catch, and so the wording "which symbol will segfault" overstates it:

- A missing symbol does not segfault; the dynamic loader refuses to start the program, or
  fails at the call, with "symbol lookup error". The silent breakages are different: a
  changed **struct layout**, an inlined or template-instantiated change, a changed calling
  convention or a changed enum value, none of which show in `.dynsym`.
- Libraries a program loads with `dlopen` at run time (plugins, Python extension modules,
  GL drivers) and symbols resolved lazily at first call.
- C++ symbol mangling hides some changes and exposes harmless ones.

So it is a **sharper warning than the soname check** (fewer false alarms on harmless soname
bumps, and it finds breakage with no soname bump), not a proof that an upgrade is safe.

## The workload is small (measured)

This machine has 64 AUR packages with 1,962 ELF files (5.4 GiB in total, and 408,677 files
altogether). Only the dynamic symbol and string tables of each file need reading, a few
hundred KB at most per file, so even cold the read is bounded by about 2,000 small reads.
That is not measured end to end; a parser in Rust would not need `readelf` per file.

## How it fits emrac

- It needs the incoming files. For official packages the plan is made before download, so it
  belongs with `--inspect` (download first, then show), or an `upgrade` that has already
  downloaded; AUR packages are built before they are installed, so the built package can be
  compared with the installed one.
- It extends the existing `rebuild --check` and the `linkcheck` lines under a plan; it does not
  need a new command, and `emrac rebuild` can already queue the rebuilds.
- It is an *advice* feature in the `recommend` spirit: it reports, it does not stop pacman.
- New dependency: an ELF reader (a small, well-known crate) or a hand-written reader of the
  dynamic section, which is a few hundred lines; ELF from the AUR and `~/.local` is untrusted
  input, so the reader must be bounds-checked and fuzzed.

## Open questions

- Scope: only AUR and `~/.local`, as proposed, or also official packages that depend on the
  library (Arch rebuilds those, so they are fine unless the soname was kept)?
- Symbol versioning and `--as-needed`: how to read which library an undefined symbol is
  expected to come from.
- Where to report: in the plan, as a pre-flight check, and in `report` afterwards?
