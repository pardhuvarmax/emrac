# Working on emrac: how things are built and checked

Practical knowledge from building emrac. Each recipe was run for real; the date is
when it last worked.

## A local development package (verified 2026-12-13)

The package you install to test on a real machine is built from `HEAD`, not from a
tag, and with the next `pkgrel`. Recipe:

1. In a scratch directory: `git archive --prefix=emrac-local/ -o emrac-local.tar.gz HEAD`.
2. Copy the release `PKGBUILD` and change four things: `pkgrel` to the last built
   package's number plus one; `source=("emrac-local.tar.gz")`; `sha256sums=('SKIP')`;
   `cd emrac-local` in every function instead of `cd "$pkgname-$_tag"`. Leave out
   `check()` (the tests already ran in CI).
3. Build with `PATH=/usr/bin:/usr/sbin:/bin makepkg -f --noconfirm`. A cargo from
   another toolchain earlier on `PATH` (for example from nix) breaks the linking.
4. Move the new package next to the repository and delete the previous one. Install
   it with `emrac install <file> --yes` (or `sudo pacman -U`).

For cargo itself (tests, CI): `PATH=/usr/bin /usr/bin/cargo ...`.

The release `PKGBUILD` stays untouched: when a tag's values (version, tag, checksum)
are needed, they are given as text, not written into it.

## After a release tag is public

These steps need the public tarball (they download it to compute a SHA-256), so
they wait until the tag is pushed:

- `dev/pin-install-script.sh <tag>` (the install script pins the release);
- `dev/release-index.sh <tag> stable "<summary>"`, plus a news item in `releases.json`;
- the Download text, the "Release" line and the Releases list in `index.html`;
- the AUR package values (`pkgver`, `_tag`, the SHA-256) for the maintainer's own
  `PKGBUILD`;
- a GitHub release from `docs/releases/<tag>.md` only if asked for.

Plan documents for later slices go in `docs/plan/<tag>/`; their numbers restart at u1
after a tag.

## Running emrac from an automated session without handling a password

A session that runs `emrac install` cannot type a `sudo` password, and should not
see one. Use an askpass helper: a two-line script that asks through a dialog and
prints the answer for `sudo` alone.

```sh
#!/bin/sh
exec zenity --password --title="sudo password for emrac" --text="$1"
```

Run `SUDO_ASKPASS=/path/to/askpass.sh emrac install ... --yes`. With no terminal,
`sudo` uses the helper by itself (`sudo -A` is only needed when there is a
terminal). The script is in
[`../tools/terminal-media/askpass.sh`](../tools/terminal-media/askpass.sh). Things
that went wrong before this was used (2026-12-13):

- Feeding answers to prompts by timing sent a keystroke to `sudo`'s password prompt.
  Two wrong passwords later `sudo` gave up and emrac recorded **failed
  transactions** (`tx-73` to `tx-75`) although pacman never started. They were
  cleared with `emrac history ack tx-73 tx-74 tx-75`; the ledger then needs
  `emrac history sync`, which itself needs `sudo`.
- If the answers have to be scripted at all, match on the prompt's text (and stop
  the process on any other prompt, above all a password one) rather than waiting a
  fixed time.

## Facts worth keeping about emrac's own behavior (seen 2026-12-13)

- `emrac install <aur-package>` shows the PKGBUILD for review **once per package**
  ("first build"). Declining at that prompt still remembers it, so a second run
  skips the review and goes straight on to the build and `sudo pacman -U`.
- `emrac rollback --dry-run` refuses when the package files of the transaction are no
  longer in the pacman cache or the AUR build cache ("these package files aren't on
  this machine").
- `emrac upgrade --dry-run` lists every package in the plan (177 here), so a
  screenshot of it is cropped.
- A run that is cut off after the plan is accepted but before pacman starts is
  recorded as a failed, "interrupted" transaction and `doctor` counts it until it is
  acknowledged.
