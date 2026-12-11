# Slice u30 (after r3) — `emrac perfmark`: measuring emrac itself

How fast is emrac? Not how long pacman takes: how long emrac takes, to start, to answer and to draw, and how much CPU
and memory that costs. `emrac benchmark` measures what an installed *package* costs to start; this measures *emrac*.

```
emrac perfmark                      # a standard set of commands that read
emrac perfmark deps pacman          # one command, as you would type it after `emrac`
emrac perfmark --runs 15 status
emrac perfmark --save before        # keep this run, in emrac-perf/ (nothing to path)
emrac perfmark --against before     # a later run, compared with it
emrac perfmark --list               # what is kept
emrac perfmark --json               # the data
```

```
perfmark  7 runs after 1 warm-up each · emrac 0.3.0 · 24 cores · read only, offline

command         median   total  fastest     p95     cpu  memory  runs
--version       791 µs  4.1 ms   756 µs  862 µs  4.2 ms  21 MiB  █▃▆▃▃▅▁
status --short  243 ms  263 ms   239 ms  247 ms  242 ms  70 MiB  ▅█▃▆▁▆▄
orphans         119 ms  131 ms   115 ms  130 ms  119 ms  25 MiB  ▂█▂▂▁▃▃
deps pacman      22 ms   34 ms    21 ms   22 ms   22 ms  25 MiB  ▄▄█▂▅▁▄
```

| Column | Is |
|---|---|
| `median` | emrac's own time over the runs: the figure to compare. The median, not the mean: one slow run (a cold cache, another program) says nothing about emrac. Taken from the start of `main`, without what emrac waited for (the timing line of u28) |
| `total` | seen from outside, from starting the process to its end: the start-up of the program is in it |
| `fastest`, `p95` | the best run, and the one near the worst (with few runs, the slowest) |
| `cpu`, `memory` | emrac's own CPU time (median; it includes the start-up, which `median` does not) and peak memory (largest) |
| `runs` | each run as a glyph, fastest to slowest of them: a steady command is a flat line |
| `against saved` | with `--against`: `same`, or `N % faster` / `N % slower`. A difference under 5 %, under a millisecond or inside the spread of the runs is `same`: noise is not a change |

A command whose runs are noisy (the spread, as the median absolute deviation, is more than 15 % of the median) says so under its row, with the range. One or two runs far slower than the rest are not noise: they are said as slower runs, and the median is not moved by them.

## Where runs are kept

`--save NAME` keeps the run **by itself** in an `emrac-perf/` directory in emrac's own directory on the machine,
`~/.local/share/emrac/emrac-perf/NAME.json`, so there is no path to remember and the runs are all in one place.
`--against NAME` and `--list` look there. `perf.dir` (`emrac config set perf.dir ~/bench`) moves the directory (an
absolute path, or one starting with `~/`); a name with a `/` in it is a path and is used as it is, so a file kept
somewhere else can still be compared with. A name must be a plain name (not empty, not starting with a dot) and is
checked before anything is measured. The directory is created when the first run is saved. In a source checkout,
`emrac-perf/` is in `.gitignore`.

## What is run, and what is not

- Each run is **a separate process**, not a call inside this one, so the start-up is measured and one run cannot warm
  the next one's memory. `--warmup` runs (default 2), which last at least 150 ms however few runs that is (the first counted runs were slower than the rest, a processor that has not left its low clock after a few runs of a command that takes a millisecond; up to 60 runs) are made first and not counted (the files are cold the first time);
  `--runs` (default 7, 1 to 200) are counted.
- Each child reports its own figures to a file named in `EMRAC_TIMING_FILE` (the numbers of the timing line, u28); the
  line is then not printed. Anyone can use it: `EMRAC_TIMING_FILE=/tmp/t.json emrac status`.
- **Only commands that read are measured, and offline.** A benchmark runs a command many times, so one that changes
  the system, asks a question or waits for a download is refused (`install`, `remove`, `upgrade`, `config`, `pin`,
  `cache`, `snapshot` and the rest; `--yes` and `--dry-run` too). What would use the network is run with `--offline`, so
  what is measured is emrac and not the connection.
- The standard set: `--version`, `--help` (the start-up), `status --short`, `status`, `orphans`, `history`,
  `deps pacman`, `rdeps pacman`, `tree pacman`, `cycles`; `--full` adds `doctor`, `timeline`, `strays`, `linkcheck`,
  `verify pacman`.
- A command that fails stops its row and is said, and the exit status is 1.
- **A benchmark does not disturb what it measures.** No spinner thread runs while it measures (the progress line is redrawn between runs, from the one thread), and the warm-up lasts at least 150 ms, so the processor is out of its low clock before the first counted run. With the animated spinner on, runs of 5 ms were scattered up to 9.6 ms.

## Not here

A trend over many saved runs; a pass or fail threshold for CI (`--against` shows the change; deciding what is too slow
is the person's); instruction counts or flame graphs (a profiler's job: `perf` and `cargo flamegraph` work on the same
binary); benchmarking commands that change the system, in a disposable container (a different slice).

## Design

`emrac-core/src/perfmark.rs` (pure, tested): `stats`, `allowed`, `child_args`, `default_suite`, `compare`, `ms_text`,
`spark`, `steadiness`, `Report` (what `--save` writes), `ChildTiming`. `emrac-cli/src/commands/perfmark.rs` runs the
processes and draws the table. `main.rs` writes the figures to `EMRAC_TIMING_FILE` instead of printing the line.

## Verification

Ten unit tests (the statistics, the median against a slow run, what may be measured and what may not, what is run
offline, every command of the standard set allowed, the comparison and its noise floor, the wording, the glyphs, the
steadiness, a saved report read back); a CLI test against the real binary (an install refused and nothing run, `--runs 0`,
`--json` with three runs of `--version`, `--save NAME` into emrac's directory, `--list`, `--against NAME`, `perf.dir`, a path as a name, a bad name, an unknown name, a file that is not a benchmark).
