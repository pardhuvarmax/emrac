# Slice u36 (after r3) — measure what your own flags buy, then let `recommend` use it

Idea note: [`research/ideas/flag-autotune.md`](../../../research/ideas/flag-autotune.md). This is the
"measure before building" step of its smaller path. Nothing is promoted or switched automatically.

## The problem

`recommend` adds **25 points** to a source build when the makepkg flags target the CPU
(`-march=native`), and says "a possible gain, not a measured one; `emrac benchmark` will measure
it". But `benchmark` only times `<program> --version`, the cost of *starting* a program, which says
little about the speed of the work it does, and it cannot compare two builds. So the 25 points are a
guess, and the sentence promises a measurement that does not exist.

## What it does

`emrac benchmark <pkg> --cmd '<command line>' --against-official` times one command line, as given,
against **two builds of the same package**: the installed one (the one built here) and the
repository's own binary of the same version, and says whether the difference is real.

- The command line is run through `sh -c`, as you, in the current directory, with its output
  discarded; its first word must be the bare name of one of the package's programs
  (`rg PATTERN big.txt`), because that is what is swapped. For the official side a scratch directory
  holding the official package's `usr/bin` and `usr/sbin` is put in front of `PATH`.
- The runs alternate **and the side that goes first alternates too** (installed first, then official
  first, and so on), so a machine that warms up, cools down or gets busy, or work the kernel finishes
  after a process ends, falls on both sides alike. Both sides get their program directories in front
  of `PATH` (`/usr/bin:/usr/sbin` for the installed one), so neither pays for a longer search. One
  untimed run of each comes first. `--runs N` (3 to 50, default 9) is the number
  of timed runs per side.
- The result is the two medians, the difference as a percentage, and a **noise margin** from the
  spread of the runs. The verdict is *faster* or *slower* only when the difference is larger than both
  3 % and twice the larger relative median deviation, and *no difference beyond the noise* otherwise.
  The figures are printed with the margin, so the reader can see what the verdict rests on.
- The official build is the file of the **installed version** from a package cache, or else fetched
  from the mirror or the Arch Linux Archive into emrac's own cache (`locate_file`, `locate_remote`:
  no root), and only its `usr/bin` and `usr/sbin` are unpacked, into a scratch directory removed
  afterwards. Nothing is installed or changed.
- If the installed copy is not one built here (`emrac from-source list`), both sides would be the same
  binary: it says so and runs nothing. If the repositories and the Archive no longer have that
  version, it says so.
- It asks first, as `benchmark` does ("running a package's program executes its code"), and
  `--yes` skips the question.
- The result is kept in `~/.local/share/emrac/comparisons.jsonl` (newest 200), and
  `benchmark <pkg> --history` lists it.

## What `recommend` does with it

`Facts` gets `speed: Option<SpeedGain>`: the newest comparison of that package, with its date,
command, runs, difference and margin. Where there is one, the "tuned flags" rule uses it in place of
the guess:

| Measured | Points | Cap | Reason (rule `gain-measured`) |
|---|---|---|---|
| faster beyond the noise | the same +25 as before, now backed | none | "measured: N % faster than the repository's binary on `cmd` (± M %, R runs, DATE)" |
| no difference beyond the noise | 0 | the same-flags cap | "measured: no difference beyond ± M % on `cmd` ...: your flags buy nothing here" |
| slower beyond the noise | −10 | the same-flags cap | "measured: N % slower than ..." |

With no comparison, nothing changes (the 25 points and the sentence stay, now pointing at the real
command: "`emrac benchmark PKG --cmd '...' --against-official` will measure it"). `explain` shows the
rule like any other.

## Not done

- No search over flag combinations, no profile-guided builds and no automatic promotion
  (the idea note's later steps).
- One command per comparison; no library of workloads.
- The comparison is only as good as the command the user chooses; the report says what it ran and
  does not claim more than that.
- The installed binary and the official one are assumed to be the same version; a repository that has
  moved on is not compared against (the version asked for is the installed one).

## Tests

The statistics (median, spread, the three verdicts, identical samples, a gap inside the noise, too few
runs); the first-word rule; the `PATH` prefix; which side goes first; that the official side finds a
program the installed side does not; a run that does not finish is an error; the store (append, read,
keep the newest 200) (12 in `benchmark`); the `recommend` rule in all three outcomes, the unchanged
guess naming the command, and a measurement ignored when the flags are not tuned (5); the CLI: the
two flags need each other, the bare-name rule, and the refusal for a package not built here (2); and
the control above on this machine, official against official.
(A comparison of a source build needs a package built here; none exists on this machine, so that case is
covered by the unit tests only.)
