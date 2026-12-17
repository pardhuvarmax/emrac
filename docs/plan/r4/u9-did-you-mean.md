# Slice u9 (after r4) — "did you mean": a mistyped command or package name is offered back, corrected

From `thefuck`, which the author runs: when a command fails because of a typo, offer the corrected command
and run it on a "yes". Today `emrac instll ripgrep` prints clap's tip and stops, and `emrac install
ripgrpe` says only that nothing was found.

## What it does

1. **A mistyped command.** `emrac instll ripgrep` → `emrac asks: 'instll' isn't a command. Run
   `emrac install ripgrep` instead? [Y/n]`. The candidates are every command name and alias; the nearest
   within a small edit distance is offered (one, unless two are equally near, then a short list to pick
   from).
2. **A package name that is not there.** `emrac install ripgrpe` (and `info`, `remove`, `upgrade`,
   `reinstall`, …) → `couldn't find 'ripgrpe' … Did you mean 'ripgrep'? [Y/n]`. Candidates come from the
   sync databases for a name that is missing there, and from the installed packages for a name that is
   not installed. The AUR is not asked (no extra network call); that is left for later.
3. **Yes re-runs the same command with the one word replaced**, through the normal path, so every
   confirmation of that command is asked as usual: the correction chooses a name, it never approves a
   change.

## Rules that keep it safe

- Only on a terminal (stdin and stdout), and never with `--yes`, `--json` or `--quiet`: a typo plus an
  automatic yes would run something the person did not type. In those cases the suggestion is printed as
  a plain line and nothing is run.
- End of input is not consent (the existing `prompt` rule).
- Only a name that exactly equals the failed word is replaced, and only one word. No guessing across
  several typos.
- `EMRAC_NO_SUGGEST=1` turns the question off (the plain line stays).
- Distance: Damerau–Levenshtein (a swap counts as one), case-insensitive, at most 1 edit for names up to
  4 letters, 2 up to 8, 3 beyond; names that merely start with the word are always candidates.

## Where

`emrac_core::suggest` (pure: distance, ranking, thresholds, tested), `AlpmBackend::sync_names` and
`installed_names`, and `emrac-cli`'s `main` for the two entry points (clap's invalid-subcommand error,
and the not-found errors); the re-run is `exec` of the same binary with the corrected arguments.

## Not in this slice

`emrac oops` (u10): re-run the last failed command with a fix, for failures other than typos (a stale
lock, a corrupted keyring, a 404 mirror). AUR names in the suggestions.
