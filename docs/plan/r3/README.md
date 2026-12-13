# plan/r3/

Plans for the slices of release cycle **r3**: the updates made after the `r3` release, numbered
again from `u1`. They go into the next release.

- [`u1-in-place-update.md`](./u1-in-place-update.md) — emrac updates a copy pacman does not own, in place and safely (the pacman path is unchanged).
- [`u2-recommend.md`](./u2-recommend.md) — `emrac recommend`: source or binary, from stated rules; builds are timed from now on. The first of the source-or-binary slices (u2 recommend, u3 explain, u4 score, u5 estimate/eta, u6 benchmark).
- [`u3-explain.md`](./u3-explain.md) — `emrac explain`: the reasoning behind a recommendation, input by input, and what would change it.
- [`u34-untrusted-text.md`](./u34-untrusted-text.md) — text from outside (a PKGBUILD, a diff, an AUR field, a hook, a package manifest) is shown, not obeyed: control and bidirectional characters become visible escapes where they enter emrac and in the review views.
- [`u35-undo-rehearsal.md`](./u35-undo-rehearsal.md) — `doctor` says whether `undo` would work, before it is needed: the newest five transactions are tried against the planner `undo` uses, offline.
- [`r4-scope.md`](./r4-scope.md) — what goes into the r4 release (r4 = r3 + u1–u40: measure flags, ghost install, environment capsule, config migration and the symbol-level ABI check are u36 to u40) and what follows it (u1 to u3 of the next cycle).
