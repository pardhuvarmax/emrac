# "Which package has this command?" and a shell hook (`emrac which-pkg`)

Recorded 2026-12-13 from a written proposal, with measurements of the data it would need.
An **idea**, not a decision.

## What is proposed

When you type a command that is not installed (`rg`, `btop`) in zsh, fish or bash, a light
shell hook asks emrac's **local file index** (answer in under 5 ms) which official or AUR
package provides `/usr/bin/<cmd>` and offers a one-key `emrac install`. It is said to be better
than `pkgfile` because there is no separate daemon or cron job: emrac keeps the index in
step with its normal database refreshes.

## What exists

- **`pkgfile`** is the long-standing answer: it ships the command-not-found handlers and a
  systemd service and timer (`pkgfile-update.timer`, daily by default) that refresh its cache.
  Search results say `pacman -F` has largely replaced it, and that a timer for `pacman -Fy`
  was proposed for pacman-contrib (whether it shipped was not confirmed).
- **`pacman -F`** searches the *file databases* (`core.files` and the like), which are separate
  from the ordinary package databases and are only downloaded by `pacman -Fy`.
- **emrac already depends on those file databases**, quietly. Its install and upgrade plans say,
  for example, "hooks that watch files could not be checked for ripgrep (no file list: `pacman
  -Fy` fetches them)". The hook and config-file previews (slices u4 and u5) read the `.files`
  databases when they are there. So a file-list sync would improve emrac's own plans, not only
  the shell.

## Measured here

- **No file databases on this machine** (`pacman -Fy` was never run): `pacman -F usr/bin/rg`
  answers only with "database file for 'core' does not exist". A lookup feature starts with a
  download.
- **Their size on a mirror** (compressed, from HEAD requests): `core.files` 1.5 MiB,
  `extra.files` **50.2 MiB**, `multilib.files` 0.1 MiB: about 52 MiB for a full refresh, `extra`
  being by far the largest (how often it changes was not measured). "Synced alongside the normal refreshes" therefore means **a large
  extra download on each refresh**, unless the file lists are refreshed less often or fetched
  as differences (pacman does not).
- **Start-up cost of a hook** is small: `emrac --version` takes about 2.3 ms in `perfmark`.
  The 50 MiB database is not what a hook should read; it needs a **small precomputed index**
  (names under `usr/bin` and `usr/sbin` and the package that owns each), built when the file
  databases change. The 5 ms target is then plausible; it was not measured, because there is
  no index to measure.

## What the proposal gets wrong or leaves out

1. **The AUR has no file index.** Official packages have file lists in the `.files`
   databases; AUR packages are source recipes with no list of installed files until built.
   The AUR's RPC searches names, descriptions and similar fields, not file paths (from
   memory, not checked here). For the AUR the lookup can only be a guess by *package name* or
   `provides`, and should say so. It also must not suggest an AUR package as casually as an
   official one: the suggestion is an invitation to build and run someone's recipe.
2. **"No daemon" was never the cost.** `pkgfile`'s refresh is a timer, not a daemon; the cost
   is the download and who triggers it. Whatever emrac does needs a trigger too: an opt-in
   `emrac files sync`, run by the refresh, or by hand.
3. **Root.** `pacman -Fy` needs root, so emrac would go through `sudo pacman`, which suits an
   explicit sync command and not a background refresh.
4. **Hooks fire on every typo.** The handler runs for each unknown word, so it must be quiet
   when there is no exact match, never run `sudo`, never install anything by itself, and never
   take long; a missing index must produce a one-line hint, not an error.
5. **It is a shell-integration feature**, so it is opt-in and written by the user into their
   shell setup (`emrac completion` already does that for completions): `command_not_found_handle`
   in bash, `command_not_found_handler` in zsh, `fish_command_not_found` in fish.

## A smaller version

1. **`emrac which <command or path>`**: reads the `.files` databases when they are present
   and says which package owns the path, or says clearly that the file lists are not synced and
   how to sync them. No shell hook yet; useful on its own (like `pacman -F`, in emrac's style).
2. **`emrac files sync`** (name open): runs `pacman -Fy` through the usual `sudo` path, shows the
   size first, and records it. The benefit to previews is the stated reason.
3. **A small index** written after each sync, for the hook only.
4. **`emrac shell-init <shell>`** prints the handler for the user to add. Official packages only
   by default; AUR by name match, labelled as a guess.

## Open questions

- Is a ~52 MiB refresh acceptable by default, or only when the user opts in?
- Should the index include `usr/lib` binaries and `usr/share` desktop files, or only `PATH`
  directories?
- Does the plan preview's "could not be checked" note become the nudge to enable it?
