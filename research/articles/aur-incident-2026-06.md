# The June 2026 AUR malware campaign

Researched 2026-12-13 from published articles and Arch's own advisory. This is a
reading of reports, not an analysis of the malware: no sample was obtained or run.
Each statement carries how it was checked: **[read]** the page was read in full by a
fetch; **[snippet]** only a search-result summary was seen; **[blocked]** the page
refused automated access. The list of every page and its status is in
[`../sources.md`](../sources.md).

## What the sources agree on

- It was a campaign against the **AUR**, not the official repositories. Official
  packages were not affected. **[read]** (TheNextWeb), **[snippet]** (several others)
- The attackers did **not** need to break into any account or the AUR itself. They took
  **orphaned** packages (packages with no maintainer) by *adopting* them, which any
  account may do, and changed the **PKGBUILD**: "Only the build recipe changed."
  **[read]** (TheNextWeb)
- The changed recipes pulled in an npm package named `atomic-lockfile` whose install
  hook ran a hidden binary as the package built. **[read]** (SecurityWeek, TheNextWeb)
  By 12 June the attackers had switched to a Bun-based install path and were also
  pushing brand-new malicious packages. **[read]** (SecurityWeek, citing Sonatype)
- The payload was a credential stealer: browser cookies and session tokens, SSH
  material, HashiCorp Vault tokens, GitHub and npm tokens, chat-application logins and
  more. **[read]** (both)
- Arch's response was to **freeze new account registration** while it cleaned up and to
  reset malicious commits and ban accounts. **[read]** (SecurityWeek, TheNextWeb)

## Arch's own advisory **[read]**

`https://archlinux.org/news/active-aur-malicious-packages-incident/`, dated
**2026-06-12**, by Campbell Jones. It is short.

- "We are currently experiencing a high volume of malicious package adoptions and
  updates in the Arch User Repository."
- Arch says it is working "to track down existing malicious commits and attempting to
  prevent additional malicious commits from being pushed", and that while it works on
  "a more permanent solution" three things may be affected: **creating new accounts**,
  **pushing package updates**, and **adopting or creating new packages**.
- What users are told: "review _all_ PKGBUILD and install script changes when
  updating", and report suspicious commits on the `aur-general` mailing list.
- It names no packages, no indicators of compromise, no clean-up steps, and announces
  no formal policy change.

## Where the reports disagree

| Point | One account | Another |
|---|---|---|
| How many packages | "more than 1,500 malicious packages published by June 11" (SecurityWeek, 2026-06-16) | started "at around 400", passed 1,500 over a weekend; one tracking list named 1,579, which Arch called "many, but not all" (TheNextWeb, 2026-06-16); an early headline said "over 400" |
| What the 1,500 are | packages **published** | existing packages **taken over** |
| How the takeover looked | abandoned packages were "modified" | the attackers adopted orphaned packages and, per Sonatype, **spoofed git commit data** so changes looked like they came from a long-standing maintainer; "that account, an Arch Trusted User later confirmed, was never actually compromised" |
| The "rootkit" | "rootkit-like", eBPF "likely for persistence" (SecurityWeek, citing Sonatype and StepSecurity) | optional, "only loads if the malware already has root, and is not used to gain access" (TheNextWeb, citing The Hacker News); early coverage "played up" the rootkit |
| The binary | "a Linux executable", HTTP upload | "a Rust binary", reverse-engineered by the researcher Whanos, phones home over Tor |

The counts and the rootkit claim are therefore **not settled** here. Neither
readable article names file hashes, domains or paths, and neither shows a PKGBUILD
diff.

Advice quoted in the reports: a host that ran the payload with root "should be treated
as fully untrusted: rebuild from clean media and rotate all exposed credentials"
(StepSecurity, via SecurityWeek); "read the build script before you build, and treat
any recently adopted or suddenly active package with suspicion" (TheNextWeb). Roughly
13,000 orphaned packages were still in the AUR (TheNextWeb).

A later, separate episode is reported by a search snippet only **[snippet]**: an
outlet said Arch suspended all AUR uploads after another attack that compromised over
100 packages by the same orphan route. It was not read, and nothing here depends on it.

## What it means for emrac

emrac's AUR checks already look at this route; the incident is a test of them.

- **Already there** (see [`../notes/project-decisions.md`](../notes/project-decisions.md)
  and `crates/emrac-core/src/aur_trust.rs`): trust signals for "orphaned" and "maintainer
  changed", a PKGBUILD review with a diff on every rebuild, audit rules, and a build in
  a bubblewrap sandbox with **no network**.
- **The sandbox answers the delivery.** If the recipe needs the network to fetch an npm
  package, a build with no network cannot fetch it; the attack as described needs the
  build to reach the network or a payload already in the sources. (Not tested against the
  real campaign: no sample.)
- **A maintainer signal alone is not enough.** If commit authorship can be spoofed, "the
  maintainer is the same as before" is weak evidence. The AUR's own record of *who the
  maintainer is now* and *when the package was last adopted* is the evidence that cannot
  be faked in a commit.
- **The diff is the strongest tool**, and it is what Arch itself tells people to read.
  See the ideas in [`../ideas/ideas-from-research.md`](../ideas/ideas-from-research.md)
  for what a diff-aware check could flag (a new tool such as npm or bun appearing in
  `prepare`/`build`/an install script of a package that never used it).
- **Two things in the AUR-defense plan this supports:** soak time (a package changed
  hours ago by a newly adopting account is the exact shape of this attack), and a review
  approval record (so a later change forces a new review).
