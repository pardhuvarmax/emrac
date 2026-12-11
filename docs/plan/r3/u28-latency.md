# Slice u28 (after r3) — emrac's own latency: the timing line

How long emrac itself took, from the command to its output. Not what it waited for: an installation, a build, a
download, pacman, a question nobody has answered yet. This is a measure of emrac, so those are left out and said once.

```
$ emrac status
  packages  1 behind (synced 5 days ago)
  ...
✔ status in 0.26 s · cpu 0.21 s · 14 MiB

$ emrac upgrade
  ...
✔ upgrade in 0.4 s · cpu 0.3 s · 21 MiB · waited 3 min 12 s

$ emrac info nosuchpackage
  ...
✖ info failed in 0.17 s · cpu 0.17 s · 77 MiB · waited 3.1 s
```

| Part | Is |
|---|---|
| `in 0.26 s` | emrac's own time: from the start of the command to its end, without the time every thread of emrac was waiting (for a program it started, the network, or you). An estimate, with a resolution of a few milliseconds; never less than the CPU time and never more than the wall time |
| `cpu 0.21 s` | the user and system CPU time of emrac itself (`getrusage`), not of pacman, makepkg or a compiler it started |
| `14 MiB` | emrac's own peak resident memory (`ru_maxrss`), not of the programs it started |
| `waited 3 min 12 s` | the rest of the wall time, shown when it is a second or more: what was not emrac's |

## Where it is, and why last

The line is the **last** line of a command, on standard error. The time is not known until the command has ended, and
a command's output (pacman's, a build's, a prompt) is streamed as it happens; to put the line first, the output would
have to be held back until the end. Holding back is the wrong thing for the commands that matter most (an upgrade, a
build, a question), so it is not done.

## When it shows

`clui.timing` (`[clui]`): `auto` (the default) on a terminal; `always` (also piped, but never with `--json` or
`--quiet`); `never`. Piped and in scripts `auto` prints nothing, so nothing that reads emrac's output sees a new line.
It is on every run, including `--help`, `--version` and a usage error (the ones clap ends itself). The one exception on `auto`: a command whose output another program reads (`completion`, `status --short`) has it only when its output goes to the terminal too, so `source <(emrac completion zsh)` and `$(emrac status --short)` in a prompt stay quiet; `always` has it for those as well.

## How "its own time" is read

Not from the call sites. A sampler thread looks every 4 ms at the state of every thread in `/proc/self/task`: a thread
that is running (`R`) or waiting for the disk (`D`) is emrac working; when every thread sleeps (`S`) emrac is waiting.
A program it started (pacman, makepkg, git, bwrap, sudo), a download and a prompt all put its threads to sleep,
wherever in the code they are called from, and code that is added later does not have to remember to say so. Whatever
it cannot tell is counted as emrac's, so the figure can be too high, never too low (the CPU time is the floor).

The sampler runs only when the line will be shown, so a command with no line (`status --short`, `--json`) has no sampler
and no cost.

## Not here

Per-phase timing inside a command (`emrac --timing-detail`), a history of the timings over time and a comparison with
the last release (a performance regression check): they need this to be trusted first. Timing a program emrac started
is `emrac stats` and `emrac benchmark`'s job, not this.

## Design

`emrac-core/src/latency.rs` (`begin`, `start_sampler`, `finish`, `own_time`, `thread_state`, `secs`, `memory`,
`summary`), the setting `clui.timing`, and in `emrac-cli/src/main.rs` `timing_wanted` and `print_timing` (the line is
printed after the command's own error message and before the offer to remove build tools, which asks a question).

## Verification

Unit tests of the figures (the own time between CPU and wall, durations and memory worded, the line, `waited` only from
a second, the `/proc` state parsed, the sampler counting a busy loop); a CLI test of when it shows and does not; an e2e
suite `dev/e2e/latency.sh` against a real pacman: a package whose install script sleeps four seconds is `waited`, a
question left for three seconds is `waited`, a failure says `failed in`, nothing with `--json`, `--quiet`,
`status --short`, a completion script, `never`, or piped.
