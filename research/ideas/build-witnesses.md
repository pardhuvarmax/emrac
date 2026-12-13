# Build witnesses for AUR packages (`emrac witness`)

Recorded 2026-12-13 from a written proposal, set against what Arch already records and what
the rebuilderd project says. An **idea**, not a decision.

## What is proposed

With no central server and no telemetry, emrac exports a small signed JSON **witness**
(`pkgbuild_hash`, `build_flags`, `output_pkg_sha256`) that maintainers or peers can publish
next to AUR comments or in Git repositories. When another user builds the same package with
the same flags in the sandbox, emrac checks whether the result is **bit for bit** the same
as the independent builders' results. The pitch: reproducible-builds verification for everyday
AUR packages, "proving a package compiled cleanly and deterministically without hidden
build-time injection".

## Prior art and what Arch already records

- **`.BUILDINFO`.** `makepkg` writes one into every package it builds (emrac's own
  manifest and verify code already treat it as a package member). The man page lists: `pkgname`, `pkgbase`,
  `pkgver`, `pkgarch`, `pkgbuild_sha256sum`, `packager`, the build date, `builddir`,
  `startdir`, `buildtool` and `buildtoolver`, the `buildenv` and `options` arrays, and the
  `installed` array (the packages present at build time). The build date comes from
  `SOURCE_DATE_EPOCH`, which makepkg understands since 2017 and uses to set file
  times. Seen in search results; field names differ slightly between format versions.
  A witness is, in effect, a signed digest of this file, the PKGBUILD hash and the output hash.
- **rebuilderd** (README read in full, [`../articles/reproducible-builds-and-rebuilderd.md`](../articles/reproducible-builds-and-rebuilderd.md)):
  independent rebuilds of *official* packages with the `archlinux-repro` backend, results
  published per instance; its README says that if "several rebuilders you trust report 100 %
  reproducible" for your packages you can be confident the binaries were not tampered with,
  and that a failed rebuild is more likely non-determinism than compromise. That is the same
  "agreement of independent builders" idea, centralised per instance.
- The Reproducible Builds project's guidance on recording the build environment (a page in
  the search results) covers the same ground.

So the idea is not new, and the files it needs already exist. What would be new is peers
publishing witnesses for **AUR** packages without an instance.

## What reproducibility proves, and what it does not

- **It does not show that a recipe is clean.** A PKGBUILD that downloads and plants malware
  is reproducible: every builder gets the same malicious bits. The proposal's claim
  ("without hidden build-time injection") is wrong. Reproducibility shows that the published
  binary *matches the recipe*, or that a build is deterministic; it says nothing about
  whether the recipe is safe.
- **For AUR packages built locally from the recipe**, the threat is the recipe and its
  sources, not a tampered binary, so a witness adds little for the usual case. It matters
  where someone **builds elsewhere and ships the result**: a `-bin` package repackaging an
  upstream binary (nothing to rebuild), or emrac's own cache or bundle of packages built on
  another machine of yours, where the witness is a consistency check between your machines.

## Why AUR builds rarely match bit for bit

- **Inputs float.** `-git` packages build whatever upstream is today; `SKIP` checksums accept
  any source; network access in `prepare()` is outside the pinned inputs.
- **The build environment is an input.** `.BUILDINFO` lists the installed packages; the same
  recipe built against different library versions gives different bits. Reproducing needs
  those exact versions (available from the Arch Linux Archive, which emrac already uses for
  rollback) and the same `buildenv`/`options`/flags.
- **Paths and timestamps.** `builddir` is recorded, and compilers can embed build paths unless
  they are remapped (emrac's own release package uses `--remap-path-prefix`); `SOURCE_DATE_EPOCH`
  handles file times but not everything.
- **Build tools and flags.** Different compiler versions or `-march=native` on different CPUs
  give different binaries by design, so a witness from a machine with other flags can never
  match. This is why [`flag-autotune.md`](./flag-autotune.md) and witnesses pull in opposite
  directions.

## Trust and abuse

- A witness is only as good as its signer. Without a way to know who a peer is, anyone can
  publish "independent builders agree"; the only meaningful signal is agreement among keys
  you already trust, which is TOFU again (see
  [`aur-attestation.md`](./aur-attestation.md)).
- Fake witnesses cost nothing to produce for a package nobody checks. A **mismatch** is the
  useful, hard-to-fake result, and it is usually non-determinism, not an attack.
- Where witnesses are published (AUR comments, which are untrusted text; Git repositories)
  decides what an attacker can do. Anything fetched must be treated as untrusted input and
  made safe to display, like the rest of what comes from the AUR.

## A smaller version

1. **Record the build facts emrac already knows** for every sandboxed build in the local
   history (the PKGBUILD digest, the `.BUILDINFO` digest, the output package's SHA-256, the
   flags and the CPU): no new file format, no publishing.
2. **Compare your own rebuilds.** When emrac rebuilds a package it already built, say whether
   the bits changed and, if so, what differed in the recorded inputs ("a library was a different
   version", "`-march=native` on another CPU"). That is useful, local and honest.
3. **Only then** an export of those facts, signed with the user's own key, for people who want
   to share them, with the limits above written next to the feature: agreement means
   deterministic, not safe.

## Open questions

- How often is an AUR package, built twice in emrac's sandbox on the same machine with the
  same flags, bit-identical? (Cheap to measure first: build a few and compare.)
- Should emrac make the sandbox build more reproducible (fixed build path, `SOURCE_DATE_EPOCH`,
  remapped paths) as a feature of its own?
