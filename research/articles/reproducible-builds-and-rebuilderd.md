# Reproducible builds and rebuilderd

Researched 2026-12-13. Labels: **[read]**, **[snippet]**, **[blocked]** as in
[`aur-incident-2026-06.md`](./aur-incident-2026-06.md); sources in
[`../sources.md`](../sources.md).

## What it is **[read]** (the rebuilderd README)

rebuilderd is an "independent verification system of binary packages". It "monitors the
package repository of a linux distribution and uses rebuilder backends like
archlinux-repro to verify the provided binary packages can be reproduced from the given
source code", tracks the result per package, and can produce a diffoscope report. GPL-3.0
or later, written in Rust. "rebuilderd only does the scheduling for you": a **backend**
(for Arch, `archlinux-repro`) does the rebuild and the check.

Parts: a daemon (`rebuilderd`), workers (`rebuilderd-worker`, which connect to the
daemon), a command line (`rebuildctl`, in the Arch package `rebuilderd-tools`) and, as a
separate project, a website (`rebuilderd-website`) that is what serves
`https://reproducible.archlinux.org/`.

Supported: Arch Linux (backend `archlinux-repro`), Debian (`debrebuild`), and
experimentally Tails, Alpine and Fedora.

Package states the README shows: `GOOD`, `BAD`, and `UNKWN`.

## What a client can ask **[read]**

The README says to name the instance you ask, because "there's no definite truth":

```sh
rebuildctl -H https://reproducible.archlinux.org pkgs ls --name rebuilderd
rebuildctl -H https://reproducible.archlinux.org queue ls --head
```

The only HTTP path the README shows is `/api/v0/dashboard` on the daemon (port 8484 in
its example). Package and queue endpoints are not documented there. What exactly is
compared (for instance a hash of the rebuilt file against the published one) is **not
stated in the README**; it is the backend's job.

## What it does and does not prove

- The README: "a failed rebuild is more likely due to an undeterministic build process
  instead of a supply chain compromise", and if "several rebuilders you trust report
  100% reproducible" for your packages, you can be confident the binaries have not been
  tampered with. **[read]**
- So a `GOOD` from one instance is one vote; a `BAD` is **not** evidence of tampering.

## Arch's status **[snippet]**, **[blocked]**

The Arch wiki pages (`Reproducible_Builds`, `Rebuilderd`, `Reproducible_builds/Status`)
refused automated access, so only search summaries were seen:

- Arch runs an *experimental* rebuilderd instance on its own infrastructure and
  publishes a status page; the wiki says it is still experimental and that many builds
  are not reproducible yet.
- The Reproducible Builds project's own site reports figures that differ by page and
  snapshot (one page: 86.7 % reproducible with 12,663 good and 1,809 bad packages;
  another: the `core` repository at 95.2 %). Those numbers were not checked against the
  live pages and should not be quoted as current.
- Named open problems: the kernel packages (signed modules) and `linux-docs`.

## What it means for emrac

- **A cheap, independent signal for official packages.** Before an install or upgrade
  emrac could look up each package on a rebuilder and say `reproducible by 1 instance`
  or `not reproduced (not a sign of tampering)` in the plan. It would stay advice, like
  `recommend`, never a gate: the README itself says `BAD` is usually non-determinism.
- It sits next to emrac's existing **provenance** ideas (`recommend`'s "the official
  binary is signed by Arch's keys; a source build is as trusted as its audit") and would
  put a number on the "binary or source" trust question.
- It needs network access and a choice of instance, so it belongs behind `--offline`
  handling and a config key for the instance(s); the README's advice is to ask several.
- Open question: how recent a result must be, and how a package version maps to the
  rebuilder's record. The README does not say; test with `rebuildctl` first.
