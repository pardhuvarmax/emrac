# Semantic config migration (`emrac confevolve`)

Recorded 2026-12-13 from a written proposal (named `config-evolve` there; the command is
`emrac confevolve`), with prior-art searches and a check of what emrac already does. An
**idea**, not a decision.

## What is proposed

When an upgrade leaves a `.pacnew` with breaking syntax changes (Hyprland, Waybar, Sway,
nginx dropping old keys), emrac reads the package's shipped changelog and documentation
together with the `.pacnew`'s structure and **translates your deprecated keys into the new
syntax**, showing a side-by-side *semantic* diff instead of a line diff. The pitch: `pacdiff`
only sees lines and cannot know that `old_option = true` became `new_section { enabled = true }`.

## What exists

- **`pacdiff`** (pacman-contrib) finds `.pacnew`, `.pacsave` and `.pacorig` files from the
  `backup` entries in pacman's local database and lets you view, diff, merge (with `diff3 -m`
  by default), skip, remove or overwrite; the man page also mentions `git merge-file -p` as an
  alternative engine. Pacman itself does not manage them. (Search results.)
- **`emrac pacnew`** goes further: it tells *your* edits from upstream's in a `.pacnew`
  (a three-way comparison), then keeps, takes,
  merges or edits each one after checking it; every change is recorded and revertible, and
  the upgrade plan previews which of your edited files will get a `.pacnew` (slice u5). So the
  line-level machinery, the base file, the recording and the undo are already there.
- **Migration helpers exist per project:** for Hyprland, 0.53 overhauled the window-rule
  syntax ("all your windowrules will need to be re-written"; `windowrulev2` was deprecated
  earlier), the project's wiki has migration notes, and an unofficial converter was made by a
  user; another user reported that a converter changed none of his rules. So automatic
  converters exist, are incomplete, and are written per application. (Search results; the
  release notes and wiki were not opened.)

## The premise does not match how these programs are configured

`.pacnew` files exist only for files a package lists in its `backup=()` array, which in
practice means files under `/etc`. The examples in the proposal mostly live somewhere else:

- Hyprland's, Sway's and Waybar's configs you actually edit are in `~/.config/...`. Pacman
  never creates a `.pacnew` for a file in your home directory, so `pacdiff` and `emrac pacnew`
  never see them (inference from how `pacdiff` finds files; not specific to emrac).
- On this machine, `waybar` backs up `/etc/xdg/waybar/config.jsonc` and
  `/etc/xdg/waybar/style.css`, both unmodified: the system-wide defaults, not the user's
  configuration. `hyprland` and `sway` are not installed here, so what they ship was not
  checked.

So the real problem is not "a `.pacnew` with new syntax"; it is "**the user's own config
uses syntax this upgrade removed**". The trigger has to be the *package upgrade*, and the file
to read is the user's.

## The hard part is the knowledge, not the diff

"Parse the shipped changelog and docs and translate" is a natural-language problem. There is
no structured, machine-readable record of renamed or removed options in these packages, and
the formats differ (Hyprland's own language, JSONC, INI, nginx's block syntax). A tool that
infers renames from prose would be guessing, and a wrong rewrite of someone's config is worse
than a missing one. It would also be the opposite of what the project has decided: emrac is
deterministic and auditable, with no scripting and no models in a decision path (see
[`../notes/project-decisions.md`](../notes/project-decisions.md)).

What can be deterministic is a **declarative migration table**: for a package and a version
range, a list of renames, removals and value changes, each with the format and key path it
applies to. The same idea as the file policy and other fixed-rule files emrac already uses.

## A version that fits

1. **Detect, do not rewrite.** After an upgrade of a package that has a migration table,
   read the user's config (the paths the table names, including `~/.config`) with a real
   parser for that format, and list what no longer exists: "your `hyprland.conf` line 42 uses
   `windowrulev2`, removed in 0.53". This is the `report` slot ("what the last upgrade left to
   do"), and it needs no guessing about syntax beyond the table.
2. **Propose, on a copy.** For rules marked mechanical (a rename or a simple wrap), show the
   proposed change as a diff of the user's file, apply it only on confirmation, and record it
   like every other change so `undo` can revert it (the `pacnew` machinery does this).
   Rules that need judgement stay as a message with a link to the project's migration notes.
3. **Where the tables come from** is the open problem: shipped with emrac and curated (small,
   trustworthy, always behind), or a signed feed (reaches further, and adds a trust point
   like the one discussed for the AUR blocklist). Start with a handful of well-known breaking
   changes where the table is certain.
4. **Format support:** one parser per format, bounds-checked, comment- and whitespace-preserving
   (a rewrite that reformats a user's file is not acceptable); begin with the formats that have
   an exact grammar (JSONC, TOML, INI) and treat bespoke ones one at a time.

## Open questions

- Which configs matter enough to maintain tables for, and who commits to keeping them current
  across versions?
- Should emrac act on `/etc` files only (as today), or also read files under the user's home
  after an upgrade? The second is new ground for a tool that mostly acts as root.
- How is a rewrite tested? Each rule needs an input and an expected output, and a case for
  "left alone" when the key is not present.
