# Plans for the cycle after r4

**r are the stable cycle releases; u are the rolling releases.** An update (u) is not tagged: when it
lands on `main` it becomes a signed rolling build (u4), and it ships in the next `r` release too.
Each update gets a plan here before its code. The numbers continue after the three that followed r4
(u1 `doctor` says when a newer release is out, u2 releases are always signed, u3 the unit tests hold
with a terminal).

| Slice | What | Why |
|---|---|---|
| [u4](./u4-rolling-builds.md) | Updates are signed rolling builds on a `rolling` channel, with a page of the newest ten, without a tag | r are the stable cycle releases, u are the rolling releases |
| [u5](./u5-signing-hygiene.md) | The gpg check leaves no `gpg-agent` behind; signature checks that survive a key rotation, and the rotation procedure | the gaps the signing work left |
| [u6](./u6-ghost-explains.md) | `ghost` says why it cannot run here (no overlay module after a kernel update, user namespaces off) before anything is downloaded, in colour | the raw bwrap error told a person nothing |
| [u7](./u7-confevolve-sections.md) | `confevolve`: section-aware rules and value changes | a rule that must hold in one section only, and `old = true` becoming `[new] enabled = true` |
| [u8](./u8-audit-evasions.md) | `audit` closes four evasions that an evaluation against reconstructed attack techniques found | the analyser's own claims, measured |
| [u9](./u9-did-you-mean.md) | "did you mean": a mistyped command or package name is offered back, corrected, and re-run on a yes | the `thefuck` habit, built in |
| [u10](./u10-find.md) | `emrac find`: an fzf-style package finder (fuzzy as you type, preview, multi-select) that hands the choice to the normal `install` | find a package without copying names |
| [u11](./u11-oops.md) | `oops`: re-run the last failed command with a fix (stale lock, keyring, dead mirror) | typos are not the only slip |
| [u12](./u12-speed-install-plan.md) | speed: the install plan from 1.7 s to 0.3 s (libalpm in this process instead of three pacman runs) | measured, then fixed |
| [u13](./u13-speed-upgrade-plan.md) | speed: the upgrade plan from 1.4 s to 0.8 s, and `perfmark` measures install and upgrade plans | measured, then fixed |
| u14 | `confevolve`: TOML and JSONC readers that keep comments and layout | Waybar, many tools' own configs |
| u15 | `confevolve`: a rewrite is a transaction in the history that `undo` reverts | today it has its own log |
| u16 | `capsule`: from-source flags and config overrides in the recipe; AUR packages through `bundle` | a recipe that is the whole environment |
| u17 | `ghost`: run package hooks and scriptlets inside the namespace; AUR packages (built first) | caches, schemas, `ldconfig` |
| u18 | `linkcheck --symbols`: in the plan preview; symbol versions | the check where the decision is made |

Then the three that were planned first: `which` and `files sync`, release-notes links and a
watch-list, signed-commit trust for the AUR (u14 to u16).

Not planned, because it cannot be done honestly: seeing a changed struct layout or enum value
from the dynamic symbol table (that needs debug information), and Hyprland's replacement window-rule
syntax until its wiki text can be read (it joins u7 or u8 when it can).
