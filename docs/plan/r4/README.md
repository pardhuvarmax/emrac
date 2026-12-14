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
| u6 | `confevolve`: section-aware rules and value changes | a rule that must hold in one section only, and `old = true` becoming `[new] enabled = true` |
| u7 | `confevolve`: TOML and JSONC readers that keep comments and layout | Waybar, many tools' own configs |
| u8 | `confevolve`: a rewrite is a transaction in the history that `undo` reverts | today it has its own log |
| u9 | `capsule`: from-source flags and config overrides in the recipe; AUR packages through `bundle` | a recipe that is the whole environment |
| u10 | `ghost`: run package hooks and scriptlets inside the namespace; AUR packages (built first) | caches, schemas, `ldconfig` |
| u11 | `linkcheck --symbols`: in the plan preview; symbol versions | the check where the decision is made |

Then the three that were planned first: `which` and `files sync`, release-notes links and a
watch-list, signed-commit trust for the AUR (u12 to u14).

Not planned, because it cannot be done honestly: seeing a changed struct layout or enum value
from the dynamic symbol table (that needs debug information), and Hyprland's replacement window-rule
syntax until its wiki text can be read (it joins u6 or u7 when it can).
