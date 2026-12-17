# Slice u10 (after r4) — `emrac find`: an fzf-style package finder

`fzf` is how many people already find things in a terminal: type a few letters, the list narrows as
you type, move with the arrows, mark several with Tab, see a preview, press Enter. `emrac search` needs
the query up front and prints a list that is then copied by hand into `emrac install`. `emrac find`
puts the two together without needing `fzf` installed.

## What it does

`emrac find [QUERY]` opens a full-screen finder over every package in the sync databases:

- **Fuzzy match as you type.** Space-separated terms must all match; each term matches its letters in
  order, not necessarily next to each other (`ffx` finds `firefox`). Smart case: a capital letter makes
  that term case-sensitive. A match at the start of the name, after `-`, `_` or `/`, in a run of
  consecutive letters and on a capital inside a word scores higher; an exact name or a prefix first. The
  matched letters are highlighted. Names are matched first; a term found only in the description still
  counts, ranked below.
- **A preview pane** (on terminals 100 columns or wider): version, repository, description, URL,
  dependencies, size, whether it is installed.
- **Keys:** type to filter; Up/Down, Ctrl-P/Ctrl-N, PageUp/PageDown, Home/End to move; Tab / Shift-Tab to
  mark or unmark; Enter to act; Esc or Ctrl-C to leave; Backspace, Ctrl-U (clear), Ctrl-W (delete a word)
  to edit the query.
- **Enter acts through the normal command.** On the marked packages (or the one under the cursor):
  `install` for the repositories, `info` for `--installed`, and Ctrl-R in `--installed` mode runs
  `remove`. That is the same `emrac install …` as if typed, re-run in place, so the plan, the audit and
  every confirmation happen exactly as always: the finder chooses names, it approves nothing.
- `--installed` lists what is installed instead. `--print` writes the chosen names to standard output
  and does nothing else, for `emrac install $(emrac find --print)` and scripts.

## Rules

- Needs a terminal. The screen is drawn on `/dev/tty`, not on standard output, so `--print` can be piped.
  Without one: a clear message that points to `emrac search`.
- The terminal is put back (cooked mode, cursor, main screen) on every way out: Enter, Esc, Ctrl-C,
  a panic.
- No new dependency: raw mode through `libc`, the window size through `ioctl`, drawing with plain ANSI.
- The matching, the state machine and the drawing are pure functions of their inputs, tested without a
  terminal.

## Not in this slice

The AUR (about 90 000 names; it needs a live query per keystroke and a decision about the network), a
mouse, themes beyond the project's colours, `--multi-action` menus, a finder for other lists
(snapshots, history) — the matcher and the state machine are written to be reusable for those.
