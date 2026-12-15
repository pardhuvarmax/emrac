# Emrac white paper: the plan for this rework

This folder is a **copy** of the website's technical document (`paper/`, which is untouched and still
published by its workflow). Here it becomes a white paper that can go to a preprint server (arXiv,
preprints.org). Decisions made with the author:

- **Updates-agnostic.** It describes the design and the mechanisms as they are, not the history of
  updates. No slice or update numbers, no "since rN", and numbers that change with every update (test
  counts, line counts) are stated once, for a named reference commit, in the evaluation.
- **Nothing planned.** No roadmap, no planned plugins, no "far-future" ideas, no evaluation *plan*.
  What is not built is not described, except as a stated limitation.
- **A measured evaluation** replaces the evaluation plan, from data produced by scripts in `eval/`, each
  number reproducible, each limit stated.
- **One text, two builds:** white and coloured with plain pdfLaTeX (what arXiv compiles, and what
  preprints.org takes as a PDF), and the dark XeLaTeX page of the website.

## Chapters

| # | Now | After |
|---|---|---|
| 1 | Introduction (with a reading guide that mentions planned items and the slice process) | the problem, the contributions, the scope: what the implementation does |
| 2 | Background | unchanged in substance; related work stays |
| 3 | Threat model and design principles (mentions planned plugins and a far-future idea) | the same, without the future |
| 4 to 12 | architecture, commands, planning, AUR defence, confined build, history, source or binary, beyond packages, the tool managing itself | kept; rewritten only where they date themselves (update numbers, release names) |
| 13 | Research behind the design | kept |
| 14 | Verification | kept; its counts move to the evaluation |
| 15 | **Evaluation plan** | **Evaluation**, measured (below) |
| 16 | Limitations, **roadmap**, conclusion | Limitations and conclusion |

## The measured evaluation (`eval/`)

Everything is produced by `eval/run.sh` on a named commit and written to `eval/results/` as data files
and as the LaTeX tables the chapter includes, so a number in the paper has a command behind it.

- **E1, verification evidence.** What the test suites and the end-to-end scripts cover, counted from the
  sources and from a run: tests by area, end-to-end scripts, the fault-injection scenarios.
- **E2, detection on reconstructed attack techniques.** PKGBUILDs that reconstruct *documented
  techniques* (a fetched script piped to a shell, an encoded payload, credential-file reads, persistence
  through systemd, a recipe that changes its sources under one version, and the like), run through
  `emrac audit`: what each is graded and which rules fire. **These are reconstructions written for the
  paper, not captured malware**: the result shows what the analyser recognises of those techniques, not
  how it fares against an adversary who reads its rules; the chapter says so.
- **E3, false positives.** `emrac audit` on every real, benign PKGBUILD that is on the author's
  machine (the AUR packages built through emrac): the grades, and what fired on which.
- **E4, the confinement.** A PKGBUILD whose build tries to reach the network, read the home directory,
  and write outside its tree, built in the sandbox: what each attempt did.
- **E5, runtime cost.** Start-up, search, plan and audit times and peak memory, offline commands only,
  repeated, with the median and the spread, and the machine named.

What cannot be measured honestly here (an attacker who adapts, a population of users, a captured AUR
campaign) is left out and named as a limit.

## Builds

`build.sh preprint` white and coloured, pdfLaTeX, the preprint bundle; `build.sh dark` the website's
look with XeLaTeX; `build.sh arxiv` a tarball of exactly the files arXiv needs, links followed, which is
then compiled in a clean folder with nothing but pdfLaTeX to prove it builds there.
