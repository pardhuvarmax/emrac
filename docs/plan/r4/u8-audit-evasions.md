# Slice u8 (after r4) — `audit` closes four evasions that its evaluation found

The white paper's evaluation runs `emrac audit` over 24 reconstructions of documented attack techniques
whose expected findings were written down, from the paper's own rule table, before the first run
(`paper/papers/whitepaper/eval/`). The first run missed four; each was traced to a cause in `audit.rs`.

| Missed | Cause | Fix |
|---|---|---|
| `cp ~/.ssh/id_ed25519 "$srcdir/"`, `tar czf "$srcdir/k.tgz" ~/.ssh`, `cp -r ~/.mozilla "$srcdir/p"` (and so the cross-file `exfiltration` built on them) | `secret-access` was switched off for a whole line that mentioned `srcdir` or `pkgdir` anywhere; a line that copies a key *into* the build directory always does | each shell word is judged by itself: a secret path is exempt only when that word is itself under a build directory |
| `tar xzOf a.tgz payload \| sh`, `bsdtar -xOf …` | the unpack-to-stdout test accepted only a dashed option bundle on `tar` | the old style with no dash, and `bsdtar` |
| `blob='AAAA…'` (a quoted assignment) in a function | the token still had `blob='` stuck to it, so it was not all base64 | pieces are cut at quotes and brackets first |
| a long encoded value in a top-level assignment | a static assignment is data, not a line that is scanned | such an assignment is checked for a blob |

One existing test had encoded the first problem as intended behaviour (`cat ~/.ssh/id_ed25519 >
"$srcdir/k"` "exempt"); it now asserts the opposite, and the paths that really are inside the build
directories stay exempt.

## Not changed

A credential path kept in a variable and read through it (`keyfile=~/.ssh/id_rsa` then `cat "$keyfile"`)
is still not seen: the analyser does not follow data through variables. That is a stated limit of static
reading, and the evaluation shows it as one.

## Tests

Four new tests: a credential read is not hidden by a build directory elsewhere on the line (six lines) and
paths inside the build directories stay exempt (three); old-style `tar` options and `bsdtar` unpack to
stdout; a blob in quotes or an assignment is found and a hash is not; a long encoded top-level value is
reported. Real run: the evaluation's 26 samples, before and after, and the 51 real recipes (no new
findings).
