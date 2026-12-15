# Slice u7 (after r4) — `confevolve`: rules that know which section a setting is in, and value changes

What the first `confevolve` could not say: a rule matched a key *anywhere* in the file, so
`inherit_fullscreen` (removed from Hyprland's `master` section) would also be reported where another
section has a setting of that name, and the shipped rule had to say so in its note. And it could not say
that a setting's *value* changed (`1` is now `true`), only that a key was removed or renamed.

## 1. Sections

The reader now follows the structure of the file, for the three shapes the shipped tables need:

- **INI headers:** `[options]` starts a section that lasts until the next header (pacman.conf, many
  tools). A line `[[x]]` counts the same way.
- **Brace blocks:** `misc {` ... `}` (Hyprland's `.conf`), nested, so `a { b { key = 1 } }` is the section
  `a.b`.
- **Lua tables:** `misc = {` ... `}` or `},` (Hyprland's `hyprland.lua`), the same way.

A rule may name `section = "misc"` (or `"a.b"` for a nested one, or `""` for the top level only). A rule
with no `section` matches anywhere, as before, so nothing that was written for u39 changes meaning.
Section names are compared exactly. A block opened and closed on one line (`a { b = 1 }`) is not
interpreted and its setting is not found; neither is a section name that is computed.

## 2. Value changes

`kind = "value"` with `value_map = { "1" = "true", "0" = "false" }`: the setting `key` is reported when
its value is one of the left-hand sides, and `--apply` rewrites **only that value** to the right-hand
side, keeping the key, the spacing, a trailing comment and everything else on the line. The value is the
text after `=`, without surrounding spaces, an inline comment (` #` or a tab and `#`, so a colour such as
`#fff` or `rgba(...)` is not cut) and, inside a block, a trailing comma. A value that is not in the map
is left alone and not reported. A rule with `to` or without `value_map` (or the reverse) is refused when
the table is read, with the same strictness as the others.

## 3. Rewriting is line by line

`--apply` used to rename a key everywhere in the text. It now takes each finding's line, reads the file
again, checks that line is still the setting that was found (same key, same section, same value) and
changes only that line; one that changed since is skipped and said so. Renames and value changes share
this, and the preview shows each line as it is and as it would become.

## What it does with the shipped rules

pacman's `SyncFirst` and `TotalDownload` are now `section = "options"`; Hyprland's
`new_window_takes_over_fullscreen` is `section = "misc"` and `inherit_fullscreen` is `section = "master"`
in both `hyprland.conf` and `hyprland.lua`, so the caveat in their notes ("matched by name in any
section") is gone. There is no shipped value rule: none has been confirmed from a project's own notes,
and the engine is tested with fixed ones.

## Not done

Moving a setting to another section (`old = true` becoming `[new] enabled = true`), single-line blocks,
and formats without these shapes (JSON, TOML tables of tables with array syntax, nginx's `;`-terminated
blocks): the next slice reads TOML and JSONC.

## Tests

The reader: INI, nested braces, Lua tables with `},`, comments, a key with no `=`, inline comments, a `#`
that belongs to the value, CRLF, a trailing comma, and unbalanced braces (no panic, no negative depth).
Rules: a section rule finds its key in its section only, nested sections, the top level, a rule with no
section as before. Values: a map hit is found and a miss is not; the rewrite keeps spacing and comments;
a line that changed since is skipped. The table: `value` needs a map, others refuse one, section
characters. The shipped Hyprland rules find `inherit_fullscreen` in `master` and not in `dwindle`. CLI: a
user table with a section rule and a value rule is detected, applied (only the right lines) and reverted.
