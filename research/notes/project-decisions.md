# Decisions made while building emrac

Each entry says what was decided, when, why, and what it rules in or out. Dates are
when the decision was given.

## No scripting of any kind (2026-10-19)

**Decision.** emrac has no scripting engine, no embedded interpreter, and no
"restricted scripting layer" for hooks or workflows (not Lua, not WebAssembly used
for logic). Everything is declarative files and fixed rules.

- The restricted-scripting-layer idea was removed from `docs/feats/ideas.md`;
  `docs/feats/additions.md` states the decision and `docs/feats/feats.md` lists it
  under "Not planned".
- `--json` output "for scripting" means people scripting the CLI, which is fine.
- **Plugins stay**, as compiled WebAssembly modules (never scripts), with enforcement
  in the host: deny-by-default host calls, declared and granted capabilities,
  resource limits, host-call logging; and security checks: hash or signature
  verification, a capability audit in the install preview, version pinning, and
  re-approval when an update asks for more.
- The pacman hook editor is named **`emrac pachooks`** (list, show, new --template,
  edit, test, enable, disable), because `emrac hooks` in `SPEC.md` is emrac's own
  schedule/cron/events group.

**Why.** It keeps emrac deterministic and auditable. A scripting layer is a new place
to run untrusted code as the user or as root.

## Committing through libalpm instead of the `pacman` binary: far future (2026-10-15)

**Idea, not planned.** Make emrac independent of the `pacman` binary but keep
libalpm (not a reimplementation of it). Mutations would go through libalpm with a
root helper instead of `sudo pacman`.

**Why it is attractive.** Structured errors and exact plans instead of parsing
pacman's output; a cleaner journal.

**If it is ever started** (route A): an interface around every `pacman` call, a
root helper that executes only a validated plan, a libalpm backend behind a config
flag, and the container test suite run against both backends. The studies that
would feed it are [`../pacman-commit-order.md`](../pacman-commit-order.md) and
[`../alpm-hooks.md`](../alpm-hooks.md). Not part of any plan now.

## AUR malware defense: planned in r4, not before (2026-10-18)

The source document is `docs/feats/aur-defense-feat.md`. It reads as if emrac were
starting from zero; it is not.

**Already built** (so the plan should start from here): audit rules, AUR trust
signals (u20), manifest inspection, a bubblewrap build with no network, the PKGBUILD
diff shown at review. **Missing:** soak time, a signed blocklist, a review approval
hash, canary files, syscall tracing, detonation, `audit --persistence`, `incident`.

**Fixes the document needs:**

- `emrac policy show` collides with `emrac policy status|apply` (u8).
- Map BLOCK / WARN / INFO onto emrac's own levels: info, warning, high, critical.
- Drop the configurable `block_remote_exec`; it contradicts fail-closed.
- VCS (`-git`) packages change without a PKGBUILD diff, so record the upstream
  commit that was built.
- A "security fix" exemption from soak time cannot be verified; make it a per-run
  user flag.
- Section 3 points to section 7 for findings; it is section 6.
- Verify the cited incidents (they carry no years or news links) before keeping them
  as facts.

**Cheapest first slices:** soak time (the AUR record has a last-modified time);
canary decoy files in a host directory bind-mounted into the sandbox and watched
with inotify from outside (works unprivileged); a review approval ledger;
`audit --persistence`.

**Hardest open question:** who signs and maintains the blocklist or advisory feed.
It is a central trust point with a mass-block risk, and it needs rollback protection
like `repo_trust` has.

## A speed pass in every release cycle (2026-12-11)

**Decision.** Every release cycle from r4 on includes making emrac faster. Shell
prompts and bars must feel instantaneous. It came from seeing `status --short` take
the same 235 ms and 70 MiB as the full `status`.

**Method.** `emrac perfmark --full --save <rN-start>` at the start of the cycle; find
commands whose time or memory is more than the answer needs; fix them; compare with
`--against`. (`perfmark` runs read-only commands offline several times and reports
emrac's own time, not what it waited for.)

**What worked so far**

| Change | Before | After |
|---|---|---|
| Keep libalpm-derived answers keyed on a fingerprint of pacman's databases, and skip building `Sources` on a hit (`status --short`, u31, `status_gather.rs`) | 245 ms, 70 MiB | 8 ms, 21 MiB |
| One pass over the local database instead of libalpm's per-package `required_by()` (`orphans`) | 119 ms | 23 ms |
| `pacman-conf` is not run again while `pacman.conf` and its includes are unchanged (u33) | `deps` 34 ms | 22 ms (`orphans`, `tree`, `cycles` quicker too) |

**Remaining known cost.** The cold path still loads every sync database for the
"behind" count (about 100 ms).

**Rule for caches.** A cache must be tested to follow pacman at once
(`dev/e2e/status.sh`) and must never be stale.
