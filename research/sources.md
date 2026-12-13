# Sources and how each was checked

Researched 2026-12-13. A page is only said to be **read** when its text was fetched and
read in full. A **snippet** is a search-result summary; it names a lead, nothing more.
**Blocked** means the site refused the automated fetch (a bot-protection page or a
403) and nothing from it was used as a finding.

## Read

| Source | Used in |
|---|---|
| [Arch news: Active AUR malicious packages incident](https://archlinux.org/news/active-aur-malicious-packages-incident/) (2026-06-12) | [aur-incident-2026-06](./articles/aur-incident-2026-06.md) |
| [SecurityWeek: "Atomic Arch" supply chain attack hits 1,500 AUR packages](https://www.securityweek.com/atomic-arch-supply-chain-attack-hits-1500-aur-packages/) (2026-06-16) | aur-incident-2026-06 |
| [TheNextWeb: attackers hijacked over 1,500 Arch Linux packages](https://thenextweb.com/news/arch-linux-aur-malware-credential-stealer-supply-chain) (2026-06-16) | aur-incident-2026-06 |
| [Arch news: Manual intervention for pacman 7.0.0 and local repositories required](https://archlinux.org/news/manual-intervention-for-pacman-700-and-local-repositories-required) (2024-09-14) | [pacman-7-and-libalpm](./articles/pacman-7-and-libalpm.md) |
| [dnf5 `history` command](https://dnf5.readthedocs.io/en/latest/commands/history.8.html) | [transaction-history-in-other-managers](./articles/transaction-history-in-other-managers.md) |
| [Nix manual 2.22: Profiles](https://nix.dev/manual/nix/2.22/package-management/profiles) | transaction-history-in-other-managers |
| [rebuilderd README](https://github.com/kpcyrd/rebuilderd) and its [Tails setup note](https://github.com/kpcyrd/rebuilderd/blob/main/docs/setup-tails.md) | [reproducible-builds-and-rebuilderd](./articles/reproducible-builds-and-rebuilderd.md) |

## Blocked, or not found

| Source | What happened |
|---|---|
| Arch wiki: [Reproducible Builds](https://wiki.archlinux.org/title/Reproducible_Builds), [Rebuilderd](https://wiki.archlinux.org/title/Rebuilderd), [Reproducible builds/Status](https://wiki.archlinux.org/title/Reproducible_builds/Status) | bot-protection page instead of content |
| [pacman NEWS](https://gitlab.archlinux.org/pacman/pacman/-/raw/master/NEWS) and the pacman-dev mailing-list thread on the 7.1.x sandbox | bot-protection page |
| [BleepingComputer: over 400 Arch Linux packages compromised](https://www.bleepingcomputer.com/news/security/over-400-arch-linux-packages-compromised-to-push-rootkit-infostealer/) | HTTP 403 |
| a Linuxiac article on pacman 7.0 | HTTP 404 |

To get these anyway: a local clone of the pacman repository gives `NEWS` and the git log
without a browser check; the Arch wiki can be read in a browser and pasted.

## Search summaries only (leads, not findings)

- Other reports on the 2026 AUR campaign: Phoronix, The Hacker News, Privacy Guides,
  Cybernews (including a later, separate episode), a Sonatype-based write-up.
- dnf5: a Red Hat bug about `history rollback`; the RHEL 10 guide (downgrading system
  packages with `history undo`/`rollback` is not supported); the `dnf5-txnupd` plugin
  (btrfs snapshot via `tukit`).
- Nix and NixOS: `nixos-rebuild switch --rollback`; old system generations in the boot
  menu.
- Reproducible builds: the Reproducible Builds project's Arch pages and their (differing)
  percentages; the Arch wiki's statements that the Arch instance is experimental.
- snap-pac: man page and upstream repository (pre/post snapper snapshots; the
  partial-upgrade warning).
- paru 2.2.1 security changes (Linuxiac and others); the Arch wiki's AUR-helper table;
  third-party tools `aur-guard` and `pkgwatch`; RUA's bubblewrap jail.
- The 7.1.x sandbox commit on the pacman-dev list (functions added,
  `alpm_option_set_disable_sandbox()` removed, soname bumped).
- The `alpm` / `alpm-sys` Rust crates on docs.rs and lib.rs.
- SLSA v1.x specification pages and in-toto, `slsa-verifier`.
- Arch bug-tracker tickets about sandboxed `makepkg` builds (FS#35350, FS#49965).
- libabigail: the `abipkgdiff` and `libabigail(7)` man pages (man7.org, Debian) and a Red Hat
  developer blog post on `abipkgdiff` (symbol removal counted as incompatible).
- Arch's `BUILDINFO(5)` man page, the 2017 `SOURCE_DATE_EPOCH` makepkg patch and the 2021
  `buildtool` patch (pacman-dev list), and the Reproducible Builds page on recording the build
  environment.
- `binpash/try` (runs a command in an overlayfs and a namespace so its effects can be
  inspected), and notes that overlayfs in a user namespace needs Linux 5.11 or newer and the
  `userxattr` option.
- Phoronix reports on CachyOS profile-guided-optimisation gains (September 2024 and a later
  one), the Gentoo wiki's kernel-optimisation and clang-tuning pages, a Julia forum thread on
  `-march=native`, and a cross-compilation SQLite PGO/LTO test.
- The AUR's 250 KiB per-file push limit: the 2015 aur-dev patch and Arch bug reports
  FS#45564 and FS#68997.
- GitHub's REST API documentation on rate limits (unauthenticated: 60 requests per hour per IP;
  how conditional requests count is unclear for unauthenticated calls) and an issue in
  `github/docs` about it.
- `pkgfile` (Arch wiki, its update timer, the 2013 and 2021 bug and mailing-list threads about
  a timer for `pacman -Fy`).
- Mirror HEAD requests for the sizes of `core.files`, `extra.files` and `multilib.files`
  (1.5, 50.2 and 0.1 MiB, 2026-12-13).
- `repro-env` (kpcyrd): its man page, the project README and release announcements.
- Hyprland 0.53's window-rule overhaul (hypr.land news, GitHub discussions, forum, press
  coverage) and reports of converters that miss rules.
- `pacdiff(8)` (pacman-contrib) and the Arch wiki's pacman/Pacnew and Pacsave page.
- `systemd-nspawn` (Arch wiki and man page: full functionality needs privileges), bubblewrap
  and Distrobox pages.
- `ssh-keygen -Y sign` and `-Y verify` (an agwa.name blog post, Git's SSH-signing patch
  series, GitLab's SSH-signed-commits guide).

## Method and limits

Searches were run with a web search tool; pages were fetched by an automated reader that
returns what the page says. Every statement in the notes in `articles/` carries one of
the three labels above. Nothing here is from memory of the incident or of the projects:
where a page could not be read, the note says what was missing instead of filling it in.
The articles are dated 2026-06 to 2026-11 and the figures in them (package counts,
percentages) change; re-check before quoting.
