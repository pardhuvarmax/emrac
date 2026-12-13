# Optional GPU acceleration

Recorded 2026-12-13 from a written proposal, with a measurement made the same day. An
**idea**, not a decision. Short version: nothing emrac does today is a good fit, and the
one slow thing that could be helped (a few commands) is not compute-bound. The part of the
proposal that may be worth keeping is separable and has nothing to do with speed.

## What is proposed

- An opt-in compute layer, **Vulkan by default** (through `wgpu` or `ash`), with `cuda`,
  `rocm` or `cpu` selectable; always falling back to the CPU path.
- Config under `[compute]`: `backend`, `device`, `min_items_threshold` (stay on the CPU for
  small inputs), `fallback_to_cpu`.
- Lazy start: quick commands (`--help`, `status`, `history`, `emracfetch`) never touch the
  GPU runtime, to keep their start-up and memory as they are.
- Workloads named: whole-repository dependency graphs (`graph`, `cycles`, `impact`, `tree`),
  bulk hashing (`doctor`, `verify`, `history verify`, `cache`), fuzzy search and scoring over
  a large index.
- Guardrails: check that the kernel module matches the userspace driver before dispatching,
  fall back silently on any failure, report the backend's health in `doctor` and show it in
  `emracfetch`.
- Separately: keep untrusted AUR builds away from `/dev/dri` and `/dev/nvidia*` by default,
  with an explicit per-build opt-in to pass a GPU into the bubblewrap sandbox.

## What was measured (emrac 0.3.0, 24 cores, read-only, offline, `emrac perfmark --full`)

Median of 7 runs after 2 warm-ups; this is emrac's own time, waiting left out.

| Command | Median | Memory |
|---|---|---|
| `--version`, `--help` | 2.3 ms | 19 MiB |
| `history` | 11 ms | 21 MiB |
| `timeline` | 15 ms | 25 MiB |
| `status`, `status --short` | 19 ms | 21 MiB |
| `verify pacman` | 36 ms | 23 MiB |
| `deps pacman`, `rdeps pacman` | 48 ms | 25 MiB |
| `orphans` | 57 ms | 26 MiB |
| `tree pacman` | 77 ms | 26 MiB |
| `cycles` | 151 ms | 26 MiB |
| `linkcheck` | 250 ms | 55 MiB |
| `doctor` | 945 ms | 164 MiB |
| `strays` | 4.77 s | 185 MiB |

## Why it does not pay off

1. **Start-up costs more than the work.** The proposal itself puts driver start-up at about
   50 to 200 ms. Nine of the fifteen commands measured (the table groups some) finish in less time than that; even
   `cycles`, the graph command, takes 151 ms in total including loading the package databases.
   `min_items_threshold` would keep nearly everything on the CPU, so the GPU path would
   rarely run.
2. **The slow commands are not compute-bound.** `strays` (4.8 s) walks `/usr` and `/opt`
   and compares files with pacman's records: file-system and syscall work. `doctor` (0.95 s) is
   many different checks, among them reading the history chain and the ledger, systemd, disk
   and the databases. `linkcheck` reads programs from disk to see what they link against. None of these is a
   data-parallel numeric kernel.
3. **The graph is small.** A dependency graph of a couple of thousand packages is trivial
   for a linear-time algorithm on one core; what dominates `cycles` is almost certainly building
   the graph from the databases, not traversing it. (Not profiled here; a profile is the first
   step if `cycles` matters.)
4. **Hashing is limited by the disk and memory, not arithmetic.** Verifying files means
   reading them, and the data would have to cross the PCIe bus to reach a GPU. Modern CPUs
   hash SHA-256 in hardware and the work already splits across cores. (Reasoning, not
   measured here: `verify pacman` takes 36 ms.)
5. **It costs what emrac is trying not to cost.** A GPU stack is a large dependency tree
   and compile time, a bigger binary (the package is 4.4 MB today), a new place for driver
   bugs in a tool people use to repair their system, and nondeterminism between machines.
   Standing decisions point the other way: a fast, deterministic, auditable tool, and a speed
   pass in every cycle measured with `perfmark`.

## What to do about speed instead

Following the rule in [`../notes/project-decisions.md`](../notes/project-decisions.md): start
a cycle with `emrac perfmark --full --save <rN-start>`, then work down the table on the CPU
first.

- **`strays` (4.8 s):** parallelise the walk across cores (it is embarrassingly parallel by
  directory), skip trees that cannot hold strays, and keep a fingerprint cache like the one
  that made `status` fast.
- **`doctor` (0.95 s):** find which checks dominate and run the independent ones at once.
- **`cycles` and `tree`:** profile; cache the graph keyed on pacman's database fingerprint as
  `status` does.

## The part that may be worth keeping

**Device pass-through for builds, off by default.** Letting a local build that compiles
shaders or runs GPU tests see `/dev/dri` is a sandbox-policy question, not an acceleration one:
a build is untrusted code, and a GPU device node is a large kernel attack surface to hand to
it. The default in the proposal (deny) is right; a per-package, explicit, logged grant
fits the existing sandbox model (`bubblewrap` with no network). It could be written up on its
own if it comes up, without any GPU compute in emrac.

## If it is ever tried anyway

Behind a cargo feature that is off by default and not in the Arch package; a single
well-defined kernel (for example a bulk hash of the package cache) and a benchmark against
the multi-core CPU version first; an end-to-end number from `perfmark` as the bar. Do not add
a `[compute]` config or a `doctor` line until a measurement says there is something to
accelerate.
