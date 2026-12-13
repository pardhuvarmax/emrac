# Measured compiler-flag tuning with a promotion gate (`emrac autotune`)

Recorded 2026-12-13 from a written proposal, set against what emrac already measures and
against published numbers. An **idea**, not a decision.

## What is proposed

For packages under a from-source policy, try candidate flag combinations (`-march=native`,
ThinLTO, profile-guided optimisation with a workload, `mold` against `lld`) inside the
sandbox; run a short deterministic micro-benchmark or the package's own `check()`; and
**promote** the custom build only if it beats the official binary by a configured margin
(for example 5 % faster or smaller). Otherwise fall back to the official binary. The
pitch: source builds become an empirical loop instead of Gentoo-style guessing.

## What emrac has today

- `install --source` / `from-source`: a per-package policy to build from Arch's packaging
  source in the sandbox, rebuilt on upgrades, with the official binary as the alternative.
- `recommend` / `explain`: advice on source against binary. On a machine whose `makepkg`
  flags target the CPU (`-march=native` here, in `/etc/makepkg.conf`), the rules add **25 points**
  with the stated caveat "a possible gain, not a measured one; `emrac benchmark` will measure
  it".
- `benchmark <pkg>`: runs an installed package's programs with `--version` and times them
  (`--runs`, `--history`). That measures **start-up cost**, which says little about the speed
  of the work the program does.
- `stats` and the build-time records: how long builds took, which feed the time estimates.

So the pieces exist: a sandboxed source build, a policy, a measurement habit, and a
confidence-labelled recommendation. What is missing is a measurement that means something,
and a gate that uses it.

## What the evidence says about the gains

From search results (secondary reports, not reproduced here):

- CachyOS's developers report profile-guided optimisation gains per package, from a few
  percent (Git 3 to 6 %, Gzip 3 to 8 %, SQLite 8 %) to double digits (Fish up to 16.7 %,
  Bash up to 18 %, Nginx 16 %, Valkey 26 %); these are the developers' own figures,
  reported second-hand, and an earlier report speaks of "up to about 10 %".
- A controlled SQLite build-time test reported LTO 10 % and profile-guided optimisation 30 %
  over the baseline, from one benchmark.
- The Gentoo wiki says ThinLTO "may sometimes improve performance or decrease performance".
- Nothing found separates the effect of `-march=native` alone, or gives a distribution of gains
  across packages. Claims about Clear Linux benchmarks were disputed in the same results.

So large gains exist for some **CPU-bound, long-running** programs when a good profile
workload is used, and the rest is unmeasured or small. That supports a *gate* (promote only
when it wins) more than a blanket "always build native".

## Where the proposal is hard

1. **There is no generic benchmark.** `check()` is a correctness suite; its time is noisy and
   is not the program's performance. A profile-guided build needs a **representative
   workload per package**; that has to be curated by someone, per package. A threshold such as
   "5 % faster" needs a measurement that is stable to a fraction of that, on a machine
   doing other things.
2. **Cost multiplies.** Each candidate is a full build, profile-guided builds are two builds
   plus a run, and the search is over combinations. emrac estimates about 45 seconds to build
   `ripgrep`, but a large package takes hours, and every candidate repeats that. The idea fits
   small programs; it is least affordable for the packages people actually wait on (browsers,
   compilers).
3. **The baseline moves.** The official binary changes at every upgrade, so a promotion is
   only valid until the next version; the loop has to rerun on each upgrade, or the policy
   goes stale.
4. **Portability.** A `-march=native` binary can fail with an illegal instruction on a
   different CPU (a disk moved to another machine, a VM migrated). A gate must record the CPU
   it was built for and refuse to run it elsewhere, or keep the official binary beside it.
5. **Reproducibility and trust.** A custom build is "as trusted as its audit" (the
   recommendation's own wording). Flags that change the output on every machine make a result
   hard for anyone else to compare (see [`build-witnesses.md`](./build-witnesses.md)).
6. **The Gentoo comparison is unfair:** USE flags and per-package flag files are the same
   idea done by hand; what would be new is only the automatic measurement and fallback.

## A smaller path that keeps the idea

1. **Measure before building:** extend `benchmark` with a user-supplied command line
   (`--cmd 'rg pattern bigfile'`) and compare the installed official binary with a sandboxed
   build made with the user's own flags, on the same machine, with a stated error margin.
   Report; do not promote.
2. **Feed the result to `recommend`** in place of the unmeasured +25 points, so that "native
   flags" stop being a guess for the packages that were measured.
3. **Only then** a gate for packages that have a curated workload and a policy of "promote
   if at least N % better", with the CPU recorded and the official binary kept for fallback.
4. Profile-guided builds last, and only for packages with a workload someone maintains.

## Open questions

- Where do per-package workloads live (a declarative file shipped with emrac, in the style
  of the other policy files, with no scripting)?
- What margin of error is honest on a desktop machine, and how many runs does it take?
- Should promotion ever be automatic, or always a confirmed decision like other changes?
