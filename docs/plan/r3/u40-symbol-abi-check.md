# Slice u40 (after r3) — the symbol-level check before a library upgrade

Idea note: [`research/ideas/abi-symbol-check.md`](../../../research/ideas/abi-symbol-check.md). The
soname checks (`linkcheck`, `rebuild --check`) see a library *file name* go away. This reads the
**exported symbols** and names the programs that import one the new version no longer has, which
also finds a break with no soname change. libabigail's `abipkgdiff`/`abicompat` do this in a
developer's hands; here it is one line per program in the plan emrac already shows.

## What it does

`emrac linkcheck --symbols` takes the waiting upgrade and, for each upgraded official package that
ships a shared library some program outside the official packages uses:

1. **Programs** are the unpackaged ones (`/usr/local`, `~/.local`, unowned `/opt`, as `linkcheck`
   already lists) and the files of AUR (foreign) packages. For each ELF file the `DT_NEEDED` list
   is read first; only libraries somebody needs are looked at further.
2. **The new library** comes from the package file (the pacman or emrac cache, else downloaded
   without root; signature checked as `ghost` does), unpacked into a scratch directory that is
   removed afterwards. The library with the **same `DT_SONAME`** in the same directory is the
   counterpart (file names carry minor versions and change).
3. **Lost symbols** = the defined global and weak symbols of the installed library (`.dynsym`) that
   the new one no longer defines. A program is **affected** when its undefined global symbols
   (weak ones are optional and ignored) include a lost one *and* it needs that soname.
4. One line each: the program, the library, the package change, and up to five symbols.

It reports; it does not stop anything. Where the plan itself shows: **not yet**, because a plan is
made before any file is downloaded; `linkcheck --symbols` fetches what it needs, so it is the step
to run before pressing Y on a large upgrade.

## The reader

A hand-written ELF64 little-endian reader over `Read + Seek` (ELF32 and big-endian are not read):
the section header table → `SHT_DYNSYM` and `SHT_DYNAMIC` and the string tables they link to. Every
offset and size is checked against the file's length, the number of sections is capped (4096), each
table read is capped (64 MiB), a name that runs off its table is dropped, and anything malformed is
`None`, never a panic: these files come from the AUR and from home directories. Nothing is run.

## What it does not claim

- A missing symbol does not segfault: the loader refuses to start the program or fails at the
  call. The silent breaks (a struct layout, an enum value, an inlined change) are **not visible** in
  `.dynsym`, so "no symbol lost" is not "safe".
- Symbol *versions* (`GLIBC_2.x`, `.gnu.version_d`) are not read: a program is matched by symbol
  name, so a name another of its libraries also exports can be reported although it still resolves.
- Libraries opened with `dlopen` (plugins, Python extension modules) are not seen, nor are programs
  whose sections are stripped away (no section table).
- Official packages that depend on the library are not checked: Arch rebuilds those together.

## Tests

Unit: a hand-built ELF64 image (header, `.dynsym`, `.dynstr`, `.dynamic`) is read for its exports,
imports (weak undefined excluded), `DT_NEEDED` and `DT_SONAME`; truncated, oversized and
out-of-range images, a string offset past its table, a non-ELF and an ELF32 are all `None`; the
set difference and the program intersection. CLI: the command runs against an empty upgrade. A real
run: the reader against `libc.so.6` on this machine (exports contain `malloc` and `printf`, soname
`libc.so.6`) and against real AUR programs, and the whole report on this machine's waiting upgrade.
