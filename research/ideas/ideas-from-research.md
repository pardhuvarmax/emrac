# Ideas that came out of the research

Written 2026-12-13. These are **ideas, not decisions or plans**. Each one says what
prompted it, what emrac has already, what would be new, and how it fits the standing
decisions in [`../notes/project-decisions.md`](../notes/project-decisions.md) (no
scripting of any kind, an AUR-defense theme planned for r4, a speed pass every cycle).
"Evidence" says how solid the source is; "cost" is a guess from reading the code, not
an estimate from a plan.

## A. Strengthen the AUR checks (feeds the r4 theme)

### A1. Flag a new toolchain appearing in a recipe's diff

- **From:** the June 2026 campaign ([`../articles/aur-incident-2026-06.md`](../articles/aur-incident-2026-06.md)):
  an old package gained an `npm`-package install (then `bun`) in the recipe.
- **Have:** audit rules for `curl | sh`, hidden payloads and the like; a diff shown on
  rebuild; a build with no network.
- **New:** a *relative* rule on the diff: "this change adds `npm`/`bun`/`pip`/`cargo
  install`/`go install`/`gem` to `prepare`, `build`, `package` or an install script of a
  package that did not use one before" as a **high** finding, with the lines. A rule that
  needs the previous version works exactly where an absolute rule is noisy.
- **Evidence:** reports agree on the npm hook; no sample was seen. **Cost:** small, if
  the audit can already be given the old text; otherwise a field next to the new text.
- **Fit:** a fixed rule, no scripting.

### A2. Use the AUR's record of adoption, not the commit author

- **From:** TheNextWeb citing Sonatype: commit data was spoofed, "that account ... was
  never actually compromised".
- **Have:** trust signals for "orphaned" and "maintainer changed" (`aur_trust.rs`).
- **New:** make "adopted within N days and its recipe changed since you last reviewed
  it" a named signal; show *when* the maintainer changed (the AUR's own record), never
  infer it from commit authors. Combine with soak time (A3).
- **Evidence:** one article says it, citing Sonatype. **Cost:** depends on what the AUR
  record exposes; the existing signals suggest the maintainer and first-submitted time
  are already read.

### A3. Soak time (already in the r4 notes)

- A package changed or adopted hours ago is the shape of this attack. Arch's own advice
  is "review all PKGBUILD and install script changes ... especially during this time"
  (the advisory). A config key for a minimum age before an upgrade of an AUR package
  proceeds without an explicit flag. Already listed among the cheapest slices.

### A4. A review-screen test with hostile text (done 2026-12-13)

- **Done:** `defang` (in `style.rs`) makes control and bidirectional characters visible as `\x1b`-style escapes. It is applied in the PKGBUILD, diff, findings and trust views, and where untrusted text *enters* emrac: the AUR answers (`aur.rs`), audit findings, hook files, the package manifest and `.SRCINFO`. A real reproduction (a package whose hook `Exec` cleared the screen) printed the escape raw before the second step and as text after it. One test per path.

- **From:** paru 2.2.1 fixed control characters in reviews; see
  [`../articles/aur-helpers-and-review.md`](../articles/aur-helpers-and-review.md).
- **New:** a unit test with a PKGBUILD, a package description, an AUR comment and a news
  item containing `ESC[2J`, `ESC]0;...BEL`, a lone carriage return and backspaces,
  asserting the drawn output has none of them; fix whatever it finds. The PKGBUILD
  viewer was not seen to strip them (unverified; the drawing layer may).
- **Cost:** a test and, if needed, one function.

### A5. Harden the rebuild diff (done 2026-12-13)

- **Done:** the rebuild diff runs `git diff --no-ext-diff --no-textconv`.

- `git diff HEAD FETCH_HEAD` runs with no hardening flags (`aur_build.rs`). Add
  `--no-ext-diff --no-textconv` and ignore the user's diff configuration for that call.
  Cheap defence in depth; not a known exploit.

## B. History and undo (from dnf5 and Nix)

### B1. `history store` / replay

- **From:** `dnf5 history store` and `--store=PATH` (write the transaction to a
  directory instead of running it).
- **Have:** `export` / `import` and `bundle` for a machine's package set, and a signed
  ledger.
- **New:** `emrac history export <tx>`: the transaction as a plan file that can be
  carried to an offline machine and replayed (`--expect-plan` already pins a plan by id).
- **Cost:** medium; the plan id and journal exist.

### B2. Filter history by package, and a stable `--json` schema

- **From:** `dnf5 history list --contains-pkgs=NAME` (globs) and the documented JSON
  fields (`id`, `command_line`, `start_time`, `end_time`, `user_id`, `status`, and per
  package `nevra`, `action`, `reason`, `repository`).
- **Have:** `emrac history` and `--json`.
- **New:** `emrac history --package 'foo*'`, and a written, versioned description of the
  JSON for `history`, so the output is a contract for people scripting emrac.
- **Cost:** small.

### B3. `redo` for an interrupted transaction

- **From:** dnf5 documents `redo` as "useful to finish interrupted transactions".
- **Have:** `redo` for a rollback, `history recover` for cut-off transactions, and the
  "interrupted" record (seen 2026-12-13 when a run was killed before pacman started).
- **New:** nothing structural; check that "interrupted, pacman never started" offers the
  same one-step re-run (`emrac redo <tx>`) instead of only an acknowledgement.

### B4. Say which kind of rollback a machine can do

- **From:** Nix generations and snap-pac/`txnupd` are *state* rollbacks; emrac's is a
  *transaction* rollback that needs the package files. `rollback --dry-run` refuses when
  they are gone from the caches.
- **New:** `emrac doctor` or `history` could say, per recent transaction, whether it can
  still be rolled back (files present) and which cache trim would break it; the cache
  `trim`/`clean` commands already "keep what `undo` needs", this would make it visible.
- **Cost:** small to medium.

## C. Trust for official packages

### C1. A rebuilder lookup in the plan

- **From:** rebuilderd ([`../articles/reproducible-builds-and-rebuilderd.md`](../articles/reproducible-builds-and-rebuilderd.md)):
  `rebuildctl -H https://reproducible.archlinux.org pkgs ls --name <pkg>`.
- **New:** an advice line in an install or upgrade plan, and a column in `verify`: for
  each official package, "reproduced by the instance" / "not reproduced (not a sign of
  tampering)" / "unknown". Advice only, never a gate; configurable instances; honours
  `--offline`.
- **Evidence:** the README is explicit that `BAD` is usually non-determinism, and that
  you should ask several instances. **Cost:** medium (an HTTP API that is not documented
  in the README; try `rebuildctl` first). The Arch wiki and status pages were not
  readable, so the exact current coverage is unknown.

## D. Keep up with pacman and libalpm

### D1. Run the container suite on every libalpm soname change

- **From:** the 7.1.x change that removed `alpm_option_set_disable_sandbox()` and bumped
  the soname (a search summary only; see
  [`../articles/pacman-7-and-libalpm.md`](../articles/pacman-7-and-libalpm.md)).
- **Have:** the `alpm` crate with `generate`, and container tests.
- **New:** a line in the release checklist and in `emrac self diagnose`: "libalpm
  soname N, built against M", and a CI job on Arch's current pacman, so a removed function
  shows up as a failed build and not at run time.

### D2. A test with `DownloadUser` set

- pacman 7.0 downloads as a separate user; local repositories needed `chown :alpm`.
  emrac's local-package and `bundle` paths put files where pacman reads them. A test
  that sets the option and installs a local file and a bundle would show whether emrac's
  own files are readable by that user.

## Not taken up, and why

- **Snapshot-based rollback (snap-pac, tukit, btrfs):** emrac already has `snapshot` and
  `restore` of the *package set*; filesystem snapshots would tie emrac to one filesystem
  and are what snap-pac and `txnupd` already do. Interop (a hook that takes a snapper
  snapshot, a `pacman` hook, not scripting) is possible; no research here says it is
  wanted.
- **SLSA / in-toto attestations:** the specification recommends publishing provenance as
  sidecar attestations next to the artifact. Arch's official repositories do not publish
  them that this research found (not checked beyond the search); there is nothing to
  verify yet. Worth watching, not building.
- **AI review of PKGBUILDs:** third-party tools exist that do it. It would put a model's
  judgement in a security path and conflicts with "deterministic and auditable". Not
  pursued.
