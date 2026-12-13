# Slice u34 (after r3) — text from outside is shown, not obeyed

emrac draws a lot of text it did not write: a PKGBUILD, a diff of one, the lines an audit quotes,
an AUR package's description and URL, the commands in a hook file, the names in a package. A
reviewer decides from what is drawn. If any of it can act on the terminal instead of being
shown, the review can be faked.

## What was wrong

Control characters in that text were drawn as they were. `ESC[2J` clears the screen, `ESC[1;1H`
moves the cursor, a lone carriage return or a backspace overwrites what was drawn before, an OSC
sequence sets the window title, the bell beeps; and bidirectional overrides (`U+202E`) and
zero-width characters make code read differently from how it runs.

It was found in two steps:

1. Reading the code: the PKGBUILD, diff, findings and trust views printed their text raw (a
   tab was replaced, nothing else), and so did `search`, `info`, `deps` and the plan printers.
   Another AUR helper had just fixed the same class in its review screen (see
   `research/articles/aur-helpers-and-review.md`).
2. A real reproduction. A package was built on purpose whose hook had a clear-screen code and a
   carriage return in its `Exec` line, and `emrac install --dry-run ./that.pkg.tar.zst` was run on
   the installed build with the first fix: both reached the terminal. (File names inside a
   package were already shown escaped, by `bsdtar`'s listing.) This showed the first fix, which
   only covered the review views, to be incomplete.

## Design

One function, two layers.

- **`style::defang(text)`** shows each control character (C0 except newline and tab, DEL, C1)
  and each bidirectional or zero-width character as a visible escape: `\x1b`, `\x0d`,
  `\u{202e}`, `\u{200b}`. A newline, a tab and the `\r` of a `\r\n` line ending stay. Applied to
  text that is already defanged it changes nothing, so the layers may overlap.
- **At the views**: the PKGBUILD view, the diff view, the findings view and the trust view
  (`review_view.rs`) defang what they draw.
- **Where the text enters emrac**, so that every command that shows it is covered and the
  `--json` of the same data is no different: every field of an AUR answer (`backend/aur.rs`:
  name, version, description, URL, licences, depends, provides, conflicts, replaces, make-depends,
  maintainer), the values of `.SRCINFO` (`aur_trust.rs`), an audit finding's file, message and
  excerpt (`audit.rs`), a hook's file name, description and command (`hooks.rs`), and a package
  manifest's name, version, summary lines and findings (`manifest.rs`).
- The diff of a rebuild is made with `git diff --no-ext-diff --no-textconv`, so no program named
  by the checkout's attributes or the user's git configuration can run to produce it
  (`backend/aur_build.rs`).

## Behaviour change

`--json` carries the escaped text for the fields above: a description with an escape character
reads `\x1b[2J`, not the byte. Ordinary text is unchanged.

## Not done

- Text from the official repositories (signed by Arch) and the Arch news (already cleaned in
  `arch_news.rs`) is not processed again.
- Other printers were not audited one by one. The fix is at the entry points instead, so a
  new place that prints an AUR field, a finding, a hook or a manifest line is covered without
  its own call; a new *kind* of outside text needs `defang` where it comes in.

## Tests

`defang` (3), the four review views fed a hostile PKGBUILD, diff, finding and signal (3), and one
test each where the text enters: the AUR search answer, the AUR info answer (all eleven text
fields), audit findings, a hook file, and a package manifest (6). They assert that no control
character, bidirectional override or zero-width character comes out, that the escape is shown,
and that ordinary text, CRLF and non-ASCII letters are unchanged. The real reproduction above was
run again afterwards: the `Exec` line prints as `\x1b[2J\x1b[1;1HEXECFAKE\x0dEXECOVER` and no
stray control byte is in the output. 940 tests; `clippy -D warnings` clean.

## Related

- `research/articles/aur-helpers-and-review.md` and `research/articles/aur-incident-2026-06.md`:
  why the review screen is an attack surface.
- `research/ideas/ideas-from-research.md`, A4 and A5.
