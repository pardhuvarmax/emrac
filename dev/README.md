# dev/

Development/test infrastructure — not part of the shipped `emrac` product.

## release-build.sh

A release build (`target/release/emrac`) that does not embed the builder's paths: it passes `--remap-path-prefix` for the home directory, the cargo registry and the checkout, since `profile.release.trim-paths` is not stable yet. Run it from anywhere: `dev/release-build.sh`.

## e2e/

End-to-end checks of the release binary against a real pacman, run in the container below with `dev/e2e/run.sh`. See [`e2e/README.md`](./e2e/README.md).

## pin-install-script.sh

Points the root `install.sh` at a release tag: `dev/pin-install-script.sh <tag>` downloads the tag's tarball, computes its SHA-256, reads the version and rewrites the three pinned values at the top of the script. Run it after pushing a new tag and commit the result.

## ci.sh

The checks CI runs: format, clippy, tests, that the scripts parse, that the test list is current. Run it as an ordinary user (it refuses root): `dev/ci.sh`. CI makes such a user in its container and runs this through `su`.

## release.sh

Starts and finishes a release: `dev/release.sh prepare <tag> <version> ["summary"] [--channel prerelease] [--push]` checks the tree and the tests, bumps the version, writes `docs/releases/<tag>.md` and a changelog entry, commits and tags; with `--push` it pushes, and the release pipeline ([`../.github/workflows/release.yml`](../.github/workflows/release.yml)) checks the tag and runs `dev/release.sh publish <tag> --gh`, which pins `install.sh` (stable), adds the release and a news item to `releases.json`, creates the GitHub release and commits. `status` shows where things stand. See [`../docs/design/releasing.md`](../docs/design/releasing.md).

## release-review.sh

`dev/release-review.sh <tag>` prints, as markdown, what to look at before a release goes out: versions and channel, commits and files since the previous tag, and flags for a changed state schema, `install.sh`, the build recipe, workflows, license, `Cargo.lock` crates, added `unsafe` and missing notes. The release pipeline shows it before its approval step; `release.sh prepare --push` shows it and asks before pushing.

## hooks/pre-push

A git hook: pushing a release tag (`r*`) shows `release-review.sh` and asks `[y/N]` before anything leaves the machine; other pushes are untouched. Turn it on once per clone with `git config core.hooksPath dev/hooks`; `RELEASE_YES=1 git push origin <tag>` skips the question.

## hooks/pre-commit

A git hook: a commit that touches `CHANGELOG.md`, `releases.json` or `docs/tests/emrac-tests.rst` first runs `site-sync.py` and adds what it changed to the same commit; other commits are untouched. A file with changes of yours that are not staged is brought in step but left unstaged, and the hook says so. Same switch as the other hook (`git config core.hooksPath dev/hooks`); `git commit --no-verify` skips it.

## site-build.py

The project site is edited in `site/`, and `site-build.py` builds the pages from it into the repo root, where GitHub Pages serves them:

- `site/shell.html`: what every page shares (the header, the tabs, the sidebar, the footer, the styles and the scripts).
- `site/pages/<page>.html`: the content of one page each: `index`, `available`, `planned`, `source-or-binary`, `safety`, `maintainers`, `theming`, `changes`, `download`.

The output is `index.html`, `available.html`, `planned.html`, `source-or-binary.html`, `safety.html`, `maintainers.html`, `theming.html`, `changes.html` and `download.html` at the root, the shared `assets/site.css` and `assets/site.js`, the inline pictures lifted into `assets/img/`, a `sitemap.xml` and a `robots.txt`. Links like `#built` in a page's source become `available.html`. `rolling.html` and `paper.html` are written by `rolling.py` and `paper-page.py`, which hand their content to `site-build.py` so they get the same shell; it wraps them again whenever the shell changes.

Edit the files in `site/` (or let `site-sync.py` do it), then run `python3 dev/site-build.py`. Do not edit the pages at the root: they are overwritten. `--check` fails if one is stale, and CI runs it. The pre-commit hook rebuilds the pages when it brings the site in step. To add a page: a file in `site/pages/`, a line in `PAGES` in `site-build.py`, and a heading `<h2 id="...">` at its top.

## site-sync.py

Keeps what follows from the changelog, `releases.json` and the test list in step, so it is no longer edited by hand: a row and the counter in the "After rN" drawer of the project page for each `## Slice uNN (after rN) — date — title` entry of the changelog (a row that is already there is never rewritten, so a hand-written summary stays), `u1`–`uN` in the sidebar, in `FEATURE_STATUS.rst` and in `docs/feats/feats.md`, "the thirty-five that came after it", and the number of automated tests in the README and the page. When `releases.json` has a new stable `rN`, it also turns the "After r(N-1)" drawer into the `rN` drawer (with a release row), opens an empty "After rN" drawer, adds the entry to the sidebar's list and moves "Release rN" and the Download paragraph. `python3 dev/site-sync.py` writes; `--check` says what would change (CI runs it); `--self-test` tries a new slice, a new release and the first slice after it on a scratch copy (CI runs that too). `dev/release.sh publish` runs it, so a release and its page land in one commit. What stays by hand: the prose of a release's notes and of the README's status paragraph, and the sidebar's longer descriptions.

The README's status line is derived too: `Status: **Slice rN** (version, date, the release notes' link)` and the pointer to the previous release's notes follow the newest stable release in `releases.json`; the sentences about what the release added stay by hand.

## rolling.py

The rolling builds (u4): `plan` says which build is due (a newer `Slice uN (after rK)` in the changelog than the rolling builds in `releases.json`), `build --sha SHA` makes its tarball (version `0.K.N`, deterministic, without pictures and research), adds it to the index, prunes to the newest ten and writes `rolling.html`; `page --check` keeps the page in step with the index (CI), `--self-test` is run by CI. `.github/workflows/rolling.yml` runs it after CI passes on `main`, then signs with `dev/release.sh sign`.

## paper.sh

Builds the technical paper (`paper/emrac.tex`, LaTeX) with XeLaTeX into `paper/Emrac-Technical-Document.pdf`, the file the project page serves; `--light` makes the print version (`paper/Emrac-Technical-Document-light.pdf`, also published). `dev/paper-page.py` writes the page `paper.html` and `paper/cover.png` from the `.tex` files and the PDF (its `--self-test` is run by CI). The date is fixed to the last source commit, so the same sources give the same PDF. `.github/workflows/paper.yml` runs it when `paper/` changes and commits the PDF. Needs XeLaTeX, latexmk and the fonts Inter, Inter Display and DejaVu Sans Mono. See `paper/README.md`.

## hooks/

`git config core.hooksPath dev/hooks` turns them on. `pre-commit` keeps the site in step with the changelog. `pre-push` does two things: when the remote has commits you lack (the bots commit rolling builds and the paper's PDF to `main`), it fetches them, puts your commits on top and stops that push, so you run `git push` again (`EMRAC_NO_AUTOREBASE=1` skips this); and pushing a release tag shows the release review and asks first.

## push.sh

`git push` that first takes in what the bots committed to `main` meanwhile (the rolling builds, the paper's PDF), putting your commits on top: `dev/push.sh`, or `dev/push.sh --dry-run`. `REMOTE=<url>` pushes elsewhere, for example over HTTPS when SSH stalls. A plain `git push` is rejected when a bot has committed since you last pulled.

## aur-sync.py

Writes `pkgver`, `pkgrel=1`, `_tag` and the tarball's SHA-256 of the newest stable release in `releases.json` into the AUR recipe (default `../aur-emrac/PKGBUILD`, or the path given): `python3 dev/aur-sync.py [PKGBUILD]`, `--check`, `--self-test` (run by CI). `dev/release.sh publish` runs it, so the values are not copied by hand. Nothing is pushed to the AUR.

## upstream-watch.py

Reads the new releases of the projects whose config emrac tracks (`upstream-watch.json`) and quotes the lines of their notes about breaking, removed, renamed or deprecated things; a weekly workflow opens an issue with the report. It writes no rule. `--update-state` moves the starting point; `--self-test` is run by CI.

## feed.sh

Builds and signs the migration-rules feed: `dev/feed.sh build` writes `migrations.toml` (the shipped table with a serial one higher), `dev/feed.sh sign FINGERPRINT` also writes `migrations.toml.asc`. Publish both next to `releases.json`.

## release-index.sh

Adds a release (or a news item) to the root `releases.json`, the index `emrac self sync` reads: `dev/release-index.sh <tag> [stable|prerelease] ["summary"]` downloads the tag's tarball, computes its SHA-256, reads the version and the state schema from inside it and the date from the tag's commit. `dev/release-index.sh --news <date> <category> <title> <summary> [version]` adds a news item. Run it after pushing a tag, check the diff, commit `releases.json`. The format and publishing are in [`../docs/design/release-index.md`](../docs/design/release-index.md).

## gen-tests-doc.sh

Runs the tests and rewrites [`docs/tests/emrac-tests.rst`](../docs/tests/emrac-tests.rst), the list of every passing test; `--check` fails if the committed file is stale, and CI runs it. See [`docs/tests/README.md`](../docs/tests/README.md).

## container/

A disposable Arch Linux [podman](https://podman.io/) container for testing emrac's mutating commands (`install`, `remove`, `upgrade`, AUR building) without ever touching this host's real pacman state. The container gets its own independent, freshly-synced package database at build time — it's never given access to the host's `/var/lib/pacman`. It also carries `git` and `base-devel` (compiler toolchain, `fakeroot`, etc.), needed for `makepkg` to actually build AUR packages. Only the compiled `emrac` binary is mounted in (read-only), from `target/debug/emrac`.

```sh
dev/container/run.sh
```

This builds emrac on the host, builds the container image (cached after the first run), and drops you into a shell inside it as a non-root user (`tester`, in `wheel`, with passwordless `sudo` scoped to `pacman` only — matching the real privilege model: emrac shells out to `sudo pacman`/`makepkg`, prompting interactively, never running as root itself).

Once inside:

```sh
emrac install ripgrep --yes
pacman -Q ripgrep      # confirm it actually installed, in the container
emrac remove ripgrep --yes

emrac install <some-aur-package>   # builds via makepkg, after showing the PKGBUILD
emrac upgrade --yes                # official pacman -Syu, plus any AUR packages behind
```

Verified (2026-07-17): a real install + remove cycle inside the container leaves the host's own `ripgrep` installation completely untouched.
