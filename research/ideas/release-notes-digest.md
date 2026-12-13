# A breaking-first digest of upstream release notes (`emrac news --packages`)

Recorded 2026-12-13 from a written proposal with a terminal mock-up, measured against a real
upgrade plan. An **idea**, not a decision.

## What is proposed

`emrac news --packages` turns the upstream release notes of the packages waiting in an upgrade
into a scannable digest in emrac's own style: a bordered "BREAKING / CONFIG ACTION NEEDED" box
at the top with `!` markers (an option moved, a syntax deprecated), a box of "notable feature
and performance releases" with `+` (new) and `*` (fix) markers, and one footer line for the
rest ("38 other routine or patch updates", `--all` to list them). It follows the themes and
degrades to plain output and `--json` when piped. Sources named: GitHub and GitLab release
notes and the `url` of the Arch package; a heuristic parser would pull `!`, `+` and `*` bullets
out of the Markdown.

## What exists

- **`emrac news`** reads the Arch news (unread and critical items; a critical unread item stops
  an upgrade), and the upgrade plan already prints "Arch news you haven't seen", an **update
  risk** line (for example MEDIUM, naming glibc and the kernels), advice, and pre-flight checks;
  `report` says afterwards what the upgrade left to do. A "breaking changes" slot in that plan
  is natural.
- Arch's own news is a curated list of what needs manual action. What the proposal adds is
  *upstream* notes, which Arch does not collect.

## Measured here

Today's fresh upgrade plan has **210 packages** (204 official, 6 AUR). The `URL` of each of the
204 official packages points at:

| Host | Packages |
|---|---|
| github.com | 34 (31 distinct repositories) |
| a GitLab host | 5 |
| codeberg.org | 1 |
| any other site (the project's own pages: kde.org, gnu.org, ...) | **164** |

So a GitHub/GitLab releases pipeline can reach about **20 %** of what is being upgraded
(40 of 204), and only where the maintainers publish notes through the forge's "Releases" feature
and not just tags (not measured). Four in five packages have no structured source at all.
The AUR's 6 packages have a `url` chosen by their maintainer (see below).

The offline source is nearly empty too: **3 of 1,816** installed packages ship a changelog
file (`geos`, `libgeotiff`, `proj`); `pacman -Qc waybar` says "no changelog available".

## Problems the mock-up does not show

1. **Coverage and honesty.** "38 other routine or patch updates (no breaking flags detected)"
   claims an *absence* from a keyword scan of text that mostly was never fetched. With 80 % of
   packages having no notes, "no notes found" and "nothing breaking" are different statements and
   must be shown differently. A reassuring footer built from missing data is worse than none.
2. **The mock-up's content is invented** (an option moved into a `shadow` block, ray-tracing
   "+12 %", a scheduler sync): illustrative text, not data. If emrac ever prints a line like
   that it must be the upstream author's line, **quoted verbatim with a link**, and labelled as
   unchecked; a paraphrase produced by a heuristic can be wrong, and a wrong "+12 %" or a wrong
   "no change needed" is a false statement under emrac's name.
3. **Privacy.** Fetching release notes per installed package tells GitHub (and anything on the
   path) which software you run: 31 repositories for this upgrade. The project says "no
   telemetry". It must be opt-in, off with `--offline`, ideally limited to a short watch-list
   the user names.
4. **Rate limits.** GitHub's REST documentation gives unauthenticated requests **60 per hour,
   per IP address**. 31 calls fit once, but a shared network or a second run does not. Whether
   conditional requests (ETag, a 304 reply) are free without a token is unclear in the results
   (the documentation ties it to authenticated requests; some community posts say otherwise).
   A token, if used, must follow the rule already written for secrets: referenced by path or
   environment variable, never stored.
5. **The URL is attacker-controlled for the AUR.** An AUR package's `url` is whatever its
   maintainer wrote; fetching it from the user's machine leaks the user's IP address and can
   touch internal addresses. Only `https` URLs on a short list of known forges, never
   redirected elsewhere.
6. **Mapping versions is untidy.** Arch's `pkgver` against upstream's tag (`v0.46.0`,
   `0.46.0`, `release-0.46`, date stamps, `r1234.gabcdef` for VCS packages), several tags
   between the installed and new version, and `pkgrel`-only bumps with no upstream change.
7. **Parsing Markdown for "breaking" is unreliable** both ways; the notes are untrusted text and
   must also be made safe to display (control characters), like everything else from outside.
8. **Latency and noise.** A network round trip per package makes an upgrade preview slow;
   `perfmark` shows the offline commands at tens of milliseconds, and this would not be one.

## A smaller version that keeps the value

1. **Links, not fetches.** For packages whose `url` is a known forge, the upgrade plan can print
   a **release-notes link** (`.../releases`) for the packages with the biggest changes (kernel,
   compositor, toolkit). Zero network, zero privacy cost, no heuristics, and it covers what the
   tool cannot read.
2. **Local first.** Show the package's own `.CHANGELOG` where it exists (rare, as measured) and
   the Arch news that already has an entry for it.
3. **An opt-in watch-list.** `news.watch = ["hyprland", "waybar", "neovim"]`; for those only, fetch
   the releases between the installed and new versions (a few calls), cache with ETags, and
   print the upstream lines verbatim under a "from upstream, not checked by emrac" heading,
   with the link. A keyword such as "breaking" can *order* the lines; it must not *label* the
   package.
4. **Connect it to migrations.** A breaking change that has a mechanical fix belongs with the
   config-migration tables in [`confevolve.md`](./confevolve.md); the notes can point at the rule.

## Open questions

- Is the watch-list the right default, or is a one-line "release notes: <link>" for every
  package on a known forge enough?
- Where does the digest live: `news --packages`, the plan, or `report` after the upgrade?
- Which forges and which note formats (GitHub Releases, GitLab Releases, a `CHANGELOG.md` in the
  repository) are worth supporting first?
