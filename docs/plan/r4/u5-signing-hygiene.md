# Slice u5 (after r4) — the signing work is finished properly

What u2 left: the check leaves a `gpg-agent` running for each temporary keyring, in the program as well as
in the tests; and nothing says what happens when the release key has to change.

(The rules feed already signs itself with every rolling build, u4: a rules change is an update.)

## 1. No `gpg-agent` left behind (the tests; the program was already clean)

This plan first said the program's own check left an agent running for each temporary keyring. It was
measured and that is not so: checking a signature with only a public key never starts an agent, and a
signed `self sync` leaves nothing running. The agents came from the tests, which make keys (making a
key or signing starts an agent) and then deleted the folder. Each test that makes a keyring now stops
its agent (`gpgconf --homedir DIR --kill all`) before the folder goes; three runs of the suite leave none.

## 2. Signatures that survive a rotation

A rotation signs `releases.json` and the feed with both keys for one release: old builds trust the old
key, new builds the new one. `parse_gpg_status` stopped at the first signature it could not check, so
an old build that did not know the new key would have refused a file its own key had signed. It now
looks at every signature: it succeeds when the key it trusts has a good one, and fails with the first
problem otherwise (a bad signature by the trusted key is still a failure; a signature by a key it does
not have is ignored when the trusted key's is good). `dev/release.sh sign` and `dev/feed.sh sign` sign with every key in
`RELEASE_GPG_FPR` (space separated; the first must be the one the build trusts, checked), and both
workflows put every key of the secret there, the built-in one first.

The procedure is in `docs/design/releasing.md`, Signing, Rotating the key.

## Tests

The parser: one good signature; a bad one; two signatures with the trusted one first and last; the
trusted one good and another unknown; the trusted one bad and another good (refused); only another
key's (refused). The check leaves no agent: after `verify_with_public_key` no `gpg-agent` is running for
its keyring. A real run: two keys, a file signed by both, checked with a keyring that has one.
