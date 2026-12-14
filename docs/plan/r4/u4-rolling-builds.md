# Slice u4 (after r4) — updates are signed rolling builds; releases stay the stable cycle

Updates (u) used to reach people only with the next release (r). Now every update that lands on
`main` is also a signed build you can follow without a tag: **r are the stable cycle releases, u are
the rolling releases.**

## What a person sees

```sh
emrac config set self.channel rolling
emrac self sync
emrac self upgrade        # 0.4.0 -> 0.4.3, built from source on your machine
```

`stable` (the default) ignores them, `prerelease` too. `rolling` sees everything, and takes the
highest version: a rolling build of the r4 cycle is `0.4.N` (N = the update's number), which is newer
than r4 (`0.4.0`) and older than r5 (`0.5.0`), so a rolling user moves on to r5 when it comes. Go back
with `self.channel stable`. The page [`rolling.html`](https://pardhuvarmax.github.io/emrac/rolling.html)
lists the newest ten builds with the latest highlighted, the archive of each, and its SHA-256.

## How a build is made (`.github/workflows/rolling.yml`)

1. **When:** CI passed on a push to `main`, and the changelog has a `## Slice uN (after rK)` newer than
   the rolling builds already in `releases.json` (K is the newest stable release). A push that adds no
   update makes no build. Several updates in one push make one build, for the newest.
2. **What:** `dev/rolling.py build` makes a tarball of the source at that commit that unpacks to
   `emrac-rK-uN/` with the version in `Cargo.toml` and `Cargo.lock` bumped to `0.K.N` (the check
   `self upgrade` makes on a tarball). It leaves out `assets/`, `research/`, `docs/`, the changelog and the site's
   files, pictures and earlier builds (the rest builds and passes all its tests, checked), and fixes
   order, owners and times, so one commit always gives the same bytes: about 0.9 MiB (it was 1.5 MiB
   before `docs/` and the site files were left out).
3. **Where:** `rolling/emrac-rK-uN.tar.gz` on the project page, the entry in `releases.json` (channel
   `rolling`, tarball and page on the index's own host), and the page `rolling.html`. The newest ten are
   kept; older files leave the working tree, but **git history keeps every build for good**: about 0.9 MiB each, compressed already, so 100 updates add about 90 MiB that every clone downloads (the whole repository is 9.6 MiB packed today). Removing them later means rewriting history. If updates become frequent, move the archives out of the repository (a single moving `rolling` GitHub pre-release whose assets are replaced, which `releases.json` can point at because the client accepts github.com addresses).
4. **Signed:** `dev/release.sh sign` signs `releases.json` and builds and signs the rules feed, with
   the release key from the repository secrets. Without them the build stops: builds are always signed.
5. A bot commits it to `main`. That commit changes no changelog, so it starts nothing again. One group
   (`index-publish`) serialises this with the release pipeline, so the two never write the index at once.

## What the signature means (and what it does not)

A rolling build's signature says it came out of the repository's pipeline after CI passed on `main`.
It does **not** say a person reviewed it: the approval step that guards a release is not in this path,
and the release key is a repository secret, so whatever lands on `main` and passes CI is signed. A bad
commit, a stolen token with push rights or a malicious dependency update would be signed and offered to
everyone on `rolling`. That is why `rolling` is opt-in and `stable` the default, why the page says so,
and why there is a switch: `gh variable set ROLLING_PAUSED --body true` stops all rolling builds at
once. Branch protection on `main` (required reviews, or signed commits) is the stronger guard and is the
maintainer's repository setting, not something the code can enforce.

## What it does not change

The stable releases, their approval step and `releases.json`'s `stable` entries. `site-sync`,
`aur-sync` and the README status look only at numbered stable releases, so a build never changes the
page's release drawers, the README's status line or the AUR values. The client trusts a build exactly as
it trusts a release: the signed index, then the SHA-256 of the tarball.

## Tests

Client: `rolling` sees every channel's builds and `stable` and `prerelease` see none of them; a
rolling build between two stable releases is offered to a rolling user and not to a stable one; the
index accepts the channel. `dev/rolling.py --self-test` (in CI): the build that is due (none without an
update, none already built, the newest of several, only this cycle's), the version bump in both files,
a tarball from a real git repository that is the same bytes twice, unpacks to `emrac-<tag>/`, leaves
out what it should, keeps modes, and carries the bumped version; the index entry, pruning to ten and
the escaping and highlighting on the page; and `page --check` keeps `rolling.html` in step. Real run:
the tarball of the current commit builds with `--frozen` into a binary that says `emrac 0.4.3`, and its
SHA-256 equals the index's.

## Not done

A rolling build is not tested in the pipeline beyond CI having passed on the commit; the tarball is
checked to build when someone runs `self upgrade`. A client on `rolling` is not warned that a build
may be rougher than a release (the page says so).
