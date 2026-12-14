# Releasing, and receiving a small update

How a change reaches people who already run emrac, however small it is. The pieces already exist: the release index ([`release-index.md`](./release-index.md)) and `emrac self upgrade` ([`self-upgrade.md`](./self-upgrade.md)). This page ties them together and describes `dev/release.sh`, which does the repetitive part.

## What the person running emrac does

```sh
emrac self sync          # refresh the index (self upgrade also does it when it is over a day old)
emrac self news          # what changed, security and breaking items first
emrac self upgrade       # builds the release with makepkg and installs it with pacman -U
```

`emrac self upgrade --dry-run` shows the plan without doing anything. `emrac self downgrade` goes back.

## What makes a release an update

- **The version number is what counts.** A release is newer only when its `x.y.z` is higher than the installed one. A new tag with the same version (`r2` and `r2-aur`) or a changed `pkgrel` is not an update. So every release, however small, needs a version bump.
- The tarball of the tag must unpack to a folder named `emrac-<tag>`, and its `Cargo.toml` version must equal the version in the index; `self upgrade` checks both.
- `state_schema` (`STATE_SCHEMA` in `self_meta.rs`) must not go below what is on disk, or `self downgrade` refuses the older release. Raise it only when the saved files change shape.
- Tag names: letters, digits, `.`, `_`, `-`; at most 40 characters; not starting with `-` or `.`. Suggested for small updates: `r3-u1`, `r3-u2` (the update slice after `r3`), or `r3.1`.
- Channels: `stable` (everyone) or `prerelease` (only those who set `self.channel = "prerelease"`). Publish a risky change as `prerelease` first, then add the same tag as `stable` later, or release a higher version.

## What the maintainer does: the release pipeline

One command starts it; GitHub does the rest (`.github/workflows/release.yml`).

```sh
dev/release.sh status                                              # version, last tag, what is next
dev/release.sh prepare r3-u1 0.3.1 "one-line summary" --push       # check, bump, notes, commit, tag, push
```

`prepare` refuses unless the tree is clean, you are on `main`, the version is well formed and higher than the current one, and the tag is well formed and new. Unless `--skip-checks` is given it first runs `cargo fmt --check`, clippy with warnings denied, the tests and `dev/gen-tests-doc.sh --check`. It bumps the version in `Cargo.toml` and in the two `emrac` entries of `Cargo.lock`, writes `docs/releases/<tag>.md` (from the commits since the last tag, or from `--notes FILE`; it contains the line `Channel: stable` or `prerelease`, set with `--channel`), adds a changelog entry and a line in `docs/releases/README.md`, commits, and creates the annotated tag from the notes. Without `--push` it stops there and nothing leaves your machine; `--dry-run` says what it would do. `--push` pushes the commit and the tag, which starts the pipeline.

The pipeline, on a pushed tag `r*`:

1. **check** (Arch container): the tag is annotated and reachable from `main`; its notes exist; its version is higher than every version in `releases.json`; then format, clippy, tests and the test list. A failure stops everything; nothing is published.
2. **review**: `dev/release-review.sh <tag>` writes into the run's summary the versions, the channel, the commits and files since the previous tag, and what deserves a second look: a changed state schema, `install.sh`, the build recipe, the workflows, the license, new or removed crates in `Cargo.lock`, added `unsafe`, missing notes. Run it by hand with `dev/release.sh review <tag>`.
3. **approval**: the `publish` job belongs to the GitHub environment `release`, which holds the run until a required reviewer approves it in the Actions page (or rejects it, which stops the release). `prepare --push` also shows the review and asks `[y/N]` before it pushes (`--yes` skips the question). The same happens for a plain `git push origin <tag>` once the hook is on (`git config core.hooksPath dev/hooks`, once per clone): `dev/hooks/pre-push` shows the review for any pushed `r*` tag, asks on the terminal and aborts the push on anything but `y` (`RELEASE_YES=1` skips the question).
4. **publish**: `dev/release.sh publish <tag> --gh`: the tag's tarball is downloaded and its checksum taken, `releases.json` gets the release and a news item, `install.sh` is re-pinned (stable only), the project page is brought in step (`dev/site-sync.py`: the release's drawer, the sidebar, the Download text), the GitHub release is created from the notes (marked prerelease on that channel), and the result is committed to `main` by `github-actions[bot]`.

The README's status line (slice, version, date, release-notes link, and the pointer to the previous release) is brought in step by the same `dev/site-sync.py` run; only what the paragraph says the release added stays by hand. Not done by the pipeline: the AUR recipe, which lives outside the repository. `publish` prints the `pkgver`, `pkgrel`, `_tag` and `sha256sums` and, where a recipe is at `../aur-emrac/PKGBUILD` (or `AUR_PKGBUILD`), writes them into it with `dev/aur-sync.py`; after the pipeline, `git pull && python3 dev/aur-sync.py` does the same from `releases.json`. Nothing is pushed to the AUR. If the pipeline cannot run, push yourself (`git push && git push origin <tag>`) and run `dev/release.sh publish <tag>` by hand; it does the same steps, minus the commit by the bot.

If `check` fails: fix, delete the tag (`git push origin :<tag>` and `git tag -d <tag>`), and `prepare` again with a new commit; the version bump from the failed attempt is then already in `Cargo.toml`, so use that same version.

Set up once (a repository setting, not a file): create the environment with yourself as required reviewer. `<id>` is your numeric GitHub user id (`gh api user --jq .id`):

```sh
gh api -X PUT repos/pardhuvarmax/emrac/environments/release \
  --input - <<< '{"reviewers":[{"type":"User","id":<id>}]}'
```

Until that is done the environment exists without a reviewer and the run does not wait.

## Rolling builds (updates)

Releases (r) are the stable cycle. Updates (u) are rolling: when one lands on `main` and CI passes, `.github/workflows/rolling.yml` builds a signed tarball of it (`rolling/emrac-rK-uN.tar.gz`, version `0.K.N`), adds it to `releases.json` with channel `rolling`, signs the index and the rules feed, and commits that as the bot, with no tag and no approval step. `emrac config set self.channel rolling` follows them; `stable` ignores them. The newest ten are kept and shown on [`rolling.html`](https://pardhuvarmax.github.io/emrac/rolling.html). The release pipeline and this one share the group `index-publish`, so one writes the index at a time. A rolling signature means the build came out of the pipeline after CI passed on `main`; no person approves it, so `rolling` is opt-in and `gh variable set ROLLING_PAUSED --body true` stops the builds. A release (`prepare`, tag, approval) is still how a new `r` is made, and the next one is higher than every rolling build of its cycle. See `docs/plan/r4/u4-rolling-builds.md`.

## Signing

Releases are always signed once emrac has a release key built in. The index (`releases.json.asc`) and the rules feed (`migrations.toml.asc`) are signed by that key in the pipeline, after your approval, and emrac checks them against a copy of the public key inside the binary.

The key exists: fingerprint `694F740987F3AC93866B1C40051CEA2E7380B04A`, made on 2026-12-14, with its passphrase in `~/.local/share/emrac-release/` on the maintainer's machine and both as repository secrets. Back that directory and the key (`gpg --armor --export-secret-keys`) up somewhere safe: losing them means a new key and a new release that trusts it. The setup, as it was done (the key never leaves your hands except as a GitHub secret):

```sh
gpg --quick-gen-key "emrac releases <you@example.org>" ed25519 sign never   # give it a passphrase
dev/release.sh set-key <FINGERPRINT>          # writes crates/emrac-core/data/release-key.fpr and .asc: commit them
gpg --armor --export-secret-keys <FINGERPRINT> | gh secret set RELEASE_GPG_KEY
gh secret set RELEASE_GPG_PASSPHRASE          # the passphrase
```

From then on `dev/release.sh publish` signs and refuses to run unsigned, and the workflow stops if the secrets are missing. The first release that contains the key (the next one built after `set-key`) is the first that requires signatures of its users; older installs keep accepting an unsigned index until they upgrade. Until `set-key` is done nothing changes and `publish` says "NOT SIGNED". `dev/release.sh sign` signs the current files by hand (set `RELEASE_GPG_FPR`). In this setup the private key is a GitHub secret: anyone who can run the `release` environment's jobs can use it, so keep that environment's reviewers as they are.

## Rotating the key

The key emrac trusts is built into the binary, so changing it takes a release and a period where both
keys sign. Nothing is lost for people on old builds if it is done in this order:

1. Make the new key as in Signing, with the same passphrase as the old one (the pipeline has one
   passphrase). Do not run `set-key` yet.
2. Put **both** secret keys in the one secret: `(gpg --armor --export-secret-keys OLD; gpg --armor
   --export-secret-keys NEW) | gh secret set RELEASE_GPG_KEY`. The workflows sign with every key in it.
3. Run `dev/release.sh set-key NEW` and commit. From this commit on, the first key `sign` checks is NEW,
   and the pipeline puts it first and OLD after it: `releases.json` and `migrations.toml` carry two
   signatures.
4. Cut a release. Builds that trust OLD accept it by OLD's signature (they cannot check NEW's and
   ignore it); the build it contains trusts NEW, so everyone who upgrades through it follows the move.
5. Keep signing with both for as long as builds that trust only OLD are in use, then take OLD out of the
   secret. Rolling builds follow the same rule.

Only the signing is tested here, with real keys: a file signed by both is accepted by a build that
knows only OLD and by one that knows only NEW, and a file signed by NEW alone is refused by a build
that trusts OLD. If OLD is ever compromised the order above does not protect anyone, because anyone
holding OLD can sign for the builds that trust it: revoke it (the certificate is kept), and people on
those builds have to move by hand (reinstall, or `self.allow_unsigned` for one sync).

## Checking it from outside

After the second push, from a clean home:

```sh
HOME=$(mktemp -d) emrac self sync && HOME=$HOME emrac self upgrade --dry-run
```

It should name the new tag, its version and the checksum it will check.

## Limits

- The pipeline needs the repository's Actions to be allowed to write to `main` (no branch protection that blocks the bot), and the AUR recipe is written by `dev/aur-sync.py` but pushed to the AUR by you.
- The index is not signed yet: `releases.json.asc` is verified only when `self.require_signature` and `self.signing_key` are set, and no key is published.
- A copy not installed by the `emrac` pacman package is not upgraded by emrac.
- A build needs `makepkg`, a Rust toolchain, a C compiler, `fakeroot`, `tar` and about 2 GiB free; there is no prebuilt binary.
