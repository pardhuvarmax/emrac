# AUR helpers and how they handle review

Researched 2026-12-13, from search results only (**[snippet]**: no page below was read
in full; see [`../sources.md`](../sources.md)). Treat every statement as a lead to
check, not a finding.

## paru **[snippet]**

- Pacman-wrapping AUR helper with a PKGBUILD review step. A file manager can be set for
  a fuller review (`FileManager` in `paru.conf`); syntax highlighting needs `bat`.
- `paru -G` / `-Gp` download or print a PKGBUILD without building; `-Gc` prints the
  package's AUR comments.
- **Paru 2.2.1 (reported around mid-November 2026; one news URL is dated 2026-11-18) tightened review:**
  - it asks for a new review whenever the contents change, unless `SkipReview` is set;
  - it now ignores external diff commands, text conversion and repository attributes
    when it shows changes, so reviewing needs Git 2.40 or newer;
  - it fixed terminal **control characters** in package metadata, AUR comments, news and
    PKGBUILD reviews.

The last two are the interesting ones: **the review screen itself was an attack
surface.** A PKGBUILD, a comment or a news item can contain escape sequences that
change what the terminal shows (hide a line, redraw the screen), and a repository can
carry git attributes or configuration that run a program when a diff is made.

## What the Arch wiki's comparison says **[snippet]**

The wiki's AUR-helper table has columns for file review, diff view and git clone.
paru's diff view is marked "Partial"; two other tools are marked "No". The search did not
show yay's entries.

## Others named in the results **[snippet]**

- `aur-guard` and `pkgwatch`, third-party tools that sit in front of an AUR helper
  (through `PATH` order) to scan packages; one offers an opt-in review by an AI tool.
  Neither is part of an AUR helper.
- RUA, an AUR helper that builds inside a bubblewrap jail: the build directory is
  writable and the rest of the filesystem read-only by default, extra mounts through a
  `wrap_args` setting. The results do not say how it handles the network.

## What it means for emrac

- emrac already shows the PKGBUILD, marks lines that fetch or escalate, shows a diff on a
  rebuild, and builds in a bubblewrap sandbox with no network (see
  [`../notes/project-decisions.md`](../notes/project-decisions.md)).
- **Checked, and a gap found and fixed (2026-12-13):** the question was whether the review screen strips or neutralizes
  terminal control characters (escape, carriage return, backspace, the bell, OSC
  sequences) in PKGBUILD text, install scripts, AUR comments, package descriptions and
  Arch news. In the code, `arch_news.rs` replaces control characters with spaces, and
  the PKGBUILD viewer (`review_view.rs`) replaces tabs; no equivalent step was found for
  the PKGBUILD text there, but the drawing layer may do it. A test with a PKGBUILD
  containing `ESC[2J` and a carriage return would settle it.
- **Checked in the code (2026-12-13):** the rebuild diff is made by
  `crates/emrac-core/src/backend/aur_build.rs` as a plain `git diff HEAD FETCH_HEAD` in
  the AUR checkout (`git_output`), with no `--no-ext-diff` or `--no-textconv` and no
  other git hardening flag. How real that is depends on the machine: a diff or
  text-conversion driver named by a repository's `.gitattributes` only runs if a driver
  of that name is defined in a git **config** file, and a fetched repository cannot ship
  its own config; so the exposure is limited to drivers the user (or the system) has
  configured. Adding `--no-ext-diff --no-textconv` (and ignoring the user's diff
  configuration for this call) is a cheap, one-line way to close the question the way
  paru did. Not tested against a hostile repository.
