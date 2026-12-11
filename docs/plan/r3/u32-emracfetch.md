# Slice u32 (after r3) — `emrac emracfetch`

An easter egg: the neofetch/fastfetch of emrac. The logo beside what emrac knows about itself and this machine, in the
colours of the theme. It is not in `emrac --help` (a hidden command, also `emrac emracf`), but it is made like the rest:
no libalpm handle, no network, plain when piped, set up in `config.toml`.

```
$ emrac emracfetch

 _____   __  __   ____       _       ____    sicmundus@archlinux
| ____| |  \/  | |  _ \     / \     / ___|   ───────────────────
|  _|   | |\/| | | |_) |   / _ \   | |       emrac     0.3.0-66
| |___  | |  | | |  _ <   / ___ \  | |___    packages  1816 installed, 1 behind, 18 orphans
|_____| |_|  |_| |_| \_\ /_/   \_\  \____|   repos     core, extra, multilib
                                             libalpm   16.0.1
                                             history   70 transactions
                                             upgrade   last upgrade today
                                             news      all read
                                             holds     13 held back
                                             sandbox   bubblewrap (/usr/bin/bwrap)
                                             os        Arch Linux
                                             ...
                                             speed     3 ms to get here

                                             ████████████████
                                             ████████████████
```

## `[emracf]` in config.toml

| Key | Is |
|---|---|
| `logo` | `full` (five rows), `small` (four) or `none`. A logo that does not fit the window gives way to a smaller one (full, small, none), so 80 columns still has one; a value too long for the room beside the logo is clipped with `…` (a long CPU name does not cost the logo), and the logo is left out only when the information would have fewer than 40 columns |
| `modules` | what is shown and in what order, separated by commas; empty: all of them. `title, separator, emrac, packages, repos, libalpm, history, upgrade, news, holds, sandbox, os, kernel, uptime, shell, terminal, cpu, memory, theme, speed, blank, colors` |
| `gap` | columns between the logo and the information, 1 to 8 (default 3) |
| `title` | the title line; empty: `user@host` |
| `logo_color` | `gradient` (the theme's brand colour to its accent down the logo, the default) or one colour of the theme for all of it: `brand`, `accent`, `ok`, `warn`, `problem`, `note`, `package`, `version`, `command`, `path`, `heading` |

Every value is checked when it is set (`emrac config set emracf.modules title,nosuch` says which modules there are).
The colours come from the theme (`clui.theme`), so `light`, `mono` and `high-contrast` change the logo and the blocks
with everything else; piped, or with `NO_COLOR`, it is plain text, and `--json` gives the rows as data.

## What each module rests on

All from files, none from libalpm: the installed emrac and the number of packages from pacman's local database
directory; packages behind and orphans only if `emrac status` has kept them for the databases as they are (otherwise the
line says the count only); the repositories from `pacman.conf`; transactions, the last upgrade and the Arch news from
emrac's own records; holds from the pins; bubblewrap on `PATH`; the system from `/etc/os-release` and `/proc`; `speed`
is the time since the command began, the figure of the timing line. A fact that cannot be read leaves its line out; a
missing bubblewrap is said.

## Not here

Images in a terminal that can show them (kitty graphics), a logo of your own, a module that runs a command (no
scripting: the modules are the list above), and fetching anything over the network.

## Design

`emrac-core/src/emracf.rs` (pure, tested): the modules, `rows`, the logos, `choose_logo`, `compose`, `Info`.
`status_gather::extras` reads the records in the private modules. `commands/emracfetch.rs` reads the system and prints.
`EmracfConfig` in `config.rs`, the section in `config_style.rs`.

## Verification

Fourteen unit tests of the core (each module from the facts, a fact that is unknown leaving its line out, the title and
the order, aligned keys and the rule, the colour blocks, the logo to the left from the top, a narrow window, the logo
that gives way to a smaller one, a long value clipped and keeping the logo, gradient and colours, the logos being plain ASCII of equal rows, uptime in words);
one for the CPU name; a CLI test against the real binary (hidden from `--help`, the logo and the info, `emracf`, set
up by `[emracf]`, `--json`, every setting refused when it is wrong).
