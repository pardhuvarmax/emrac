# Signed author and safety attestation for AUR packages

Recorded 2026-12-13 from a written proposal (four parts: the attestation protocol, a TOML
example, a TOML plus PDF pair, and a minimal PDF layout). This note keeps what it
proposes, checks what could be checked, and says what holds up and what does not. It is an
**idea**, not a decision or a plan. It belongs with the AUR-defense theme that is planned for
r4 (see [`../notes/project-decisions.md`](../notes/project-decisions.md)); nothing here is
built, and `emrac maintain` does not exist yet.

## What is proposed

A fail-closed gate in `emrac maintain push` (neither `--yes` nor a non-interactive stdin may
skip it): the maintainer reviews and **signs** a structured declaration for one exact release,
and emrac users later verify it.

- **Pinned to a release:** `(pkgname, pkgver-pkgrel)` plus SHA-256 of `PKGBUILD`, `.SRCINFO`,
  `.install`, `.hook` files and the Git tree hash. Any edit invalidates it; a new version needs a
  new attestation. Stored under `.emrac/attestations/<pkgver>-<pkgrel>/` with a detached
  signature.
- **Chained:** each attestation carries `previous_attestation_hash`, so versions, and hand-offs
  between maintainers, form a tamper-evident chain.
- **Contents:** identity of the release; file digests; a proof that `emrac maintain check` passed
  (static audit, `.SRCINFO` parity, sandbox build and `check()`, install and upgrade tests);
  upstream sources, checksums and PGP fingerprint; signed declarations (license accuracy, no
  unmarked binaries, no hidden network or privilege use in `build()`/`package()`, inherited code
  audited); signer (AUR user, key fingerprint, UTC time).
- **Signing:** the maintainer's own key through `ssh-keygen -Y sign` (the `[aur.ssh]
  identity_file` / agent setup already sketched in `docs/feats/ideas.md`) or `gpg
  --detach-sign`; emrac never stores a private key.
- **Orphan adoption** (`emrac maintain adopt <pkg>`): inherited files are untrusted, fully
  re-audited, and an *adoption attestation* records the previous maintainer state, the commit
  taken over, and links the old chain to the new key.
- **Downstream:** `emrac install` / `upgrade` / `info` / `score` look for the attestation of the
  exact version, check the digests and signature, check continuity across a maintainer change,
  and show "origin unverified / missing attestation" (and a lower provenance score) otherwise.
- **PDF (optional second form):** a deterministic one-page certificate rendered from the TOML
  with the PDF standard fonts (no embedding, about 10 KB), bound to the TOML by a hash in the
  signed record.

The proposed document, as given:

```toml
schema_version = 1
attestation_id = "att-<pkgname>-<pkgver>-<pkgrel>-<digest>"
previous_attestation_hash = "sha256:..."   # prior version, or prior maintainer on adoption

[package]
name = "example-pkg"
version = "1.4.2"
pkgrel = "1"
epoch = 0
arch = ["x86_64"]
license = ["GPL-3.0-or-later"]
submission_type = "initial"                # "initial" | "update" | "orphan_adoption"

[artifacts]
git_tree_hash = "..."
pkgbuild_sha256 = "..."
srcinfo_sha256 = "..."
install_script_sha256 = "none"
hooks_sha256 = []

[upstream_provenance]
source_urls = ["https://..."]
upstream_checksums = ["sha256:..."]
upstream_pgp_verified = true
upstream_pgp_fingerprint = "..."

[verification_proof]
emrac_version = "..."
check_digest = "sha256:..."
static_audit = "passed (0 critical, 0 high)"
srcinfo_parity = "verified"
sandbox_build_and_check = "passed (bubblewrap offline)"
lifecycle_install_upgrade_test = "passed"

[safety_declarations]
authorship_confirmed = true
license_accurate = true
authentic_sources_only = true
no_unmarked_binaries = true
no_build_time_exfiltration = true
inherited_code_audited = true              # required for orphan_adoption

[adoption_chain]                           # when submission_type = "orphan_adoption"
prior_maintainer = "None (orphaned)"
adopted_from_commit = "..."

[signer]
aur_user = "..."
key_type = "ssh-ed25519"
key_fingerprint = "SHA256:..."
signed_at_utc = "..."
```

## What checks out

- **`ssh-keygen -Y sign` / `-Y verify`** exist and fit: signatures carry a *namespace* that must
  match on verification, and verification needs an `allowed_signers` file naming which keys
  are accepted for which identity. It needs OpenSSH 8.2 or newer (Git's SSH signing relies on
  the same commands). Seen in search results and blog and Git-list posts, not read from the man
  page. This machine has OpenSSH 10.6.
- **It fits emrac's rules:** declarative TOML, no scripting, fail-closed, keys referenced not
  stored, a local append-only ledger already exists, and the sandboxed pre-push check is already
  in `ideas.md` section 4. "Verified provenance indicator" there is the same idea.
- **Size is not a problem, but the paste has the limit wrong.** It says the AUR limits the
  *repository* to about 250 KB. What the search results show is a limit of **250 KiB per file
  (blob)**, enforced by a pre-receive hook ("maximum blob size (250.00KiB) exceeded"), set in a
  2015 patch and still reported in a 2020 bug; no 2020s source says whether it has changed. A TOML
  of a few KB and even a 10 KB PDF are far below it either way.

## What does not hold, or is not settled

1. **A self-signed declaration cannot stop a malicious author.** Someone who takes over an
   orphan to plant malware will sign "no hidden network calls: true". The 2026 campaign
   ([`../articles/aur-incident-2026-06.md`](../articles/aur-incident-2026-06.md)) was exactly
   that: valid maintainers of record, a changed recipe. What a signature gives is **continuity
   of who signs**, not honesty of what is declared.
2. **"Missing attestation" is the normal state of the whole AUR.** Almost no maintainer uses
   emrac, so a warning for it is noise until adoption is wide, and users will learn to ignore
   it. It becomes a signal only for packages that *had* an attestation chain and then lost or
   broke it.
3. **There is no trust root for "this key belongs to this AUR user".** Nothing in the proposal
   (or in what the research found) lets a downstream user confirm that key K really is
   maintainer U. The workable version is *trust on first use*: emrac pins the key it first saw
   for a package on the user's machine and raises a high signal when it changes. That needs no
   ecosystem support, which is also why it is stronger than the rest of the proposal.
4. **"Immutable" and "tamper-evident" are only as strong as the verifier's memory.** The files
   sit in a git repository the maintainer controls; a rewritten history with a fresh chain from
   "initial" looks valid to anyone who has not seen the earlier links. The verifier must keep
   the last attestation hash it saw per package (emrac's local history and ledger could hold it).
5. **The dispatch to "AUR maintainers and Trusted Users" is undefined.** The AUR is a git push
   plus a web interface; the research found no channel that receives an attestation, and
   nothing that reviews AUR pushes before they land (Arch's own advice in the 2026 advisory is
   that *users* review every PKGBUILD change). In practice the only transport is the file in
   the repository. (Not checked beyond the pages read for the incident note.)
6. **The proof-of-checks fields are claims by the maintainer's machine.** A downstream user can
   verify the digests and the signature, but not that the sandbox build passed. emrac already
   runs its own static audit and sandbox build downstream, so those fields add little.
7. **The PDF is a second artifact to keep consistent**, with a second format to parse and a
   byte-for-byte reproducibility claim to maintain (object order, compression, dates). It adds
   no information: the TOML is already human-readable. Rendering it on demand
   (`emrac maintain show --pdf`) without committing or signing it gets the reviewer-friendly
   view without those costs.

## A smaller version that keeps most of the value

1. **Verify signed commits** (and tags) of the AUR checkout with `ssh-keygen -Y verify` against
   a per-package pinned key, using the signing Git already supports (`gpg.format = ssh`). No new
   artifact; works for any maintainer who signs commits, not only emrac users.
2. **Pin the signer on first use** in emrac's local records, and show a **high** trust signal
   when the signing key, or the maintainer of record, changes: "this package's signing key
   changed since you last installed it", with the adoption information the AUR already gives.
3. **For maintainers who opt in, a short signed TOML** that only does what a verifier can check:
   it pins `PKGBUILD`, `.SRCINFO`, `.install` and `.hook` digests and the tree hash, chains to the
   previous attestation, and names the signer. Declarations and "proof" fields can be left
   out or kept as plain notes. A missing attestation lowers nothing.
4. **The adoption gate** (`maintain adopt`) is worth keeping as written: full re-audit of
   inherited files, a diff against the last chain link, and a signed record, all on the
   maintainer's side.

## Open questions

- Which key does the AUR itself associate with an account, and is it visible to others? Not
  researched; it decides whether step 2 can start from more than first use.
- Does the AUR hook accept a hidden directory such as `.emrac/` in a package repository?
  Not checked.
- Who owns the `allowed_signers` mapping on a user's machine, and how is a changed key
  approved (the same flow as `history ack`)?
- Should the verify step live in `emrac maintain verify`, `emrac verify`, or the AUR trust
  signals only? The proposal puts it in all three.
