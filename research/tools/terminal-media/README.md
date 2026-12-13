# terminal-media

Scripts that turn real `emrac` output into the images in the README. Background and
findings: [`../../notes/terminal-media.md`](../../notes/terminal-media.md).

Needs: `python3`, `script` (util-linux), `rsvg-convert` (librsvg), ImageMagick
(`magick`), `ffmpeg`, and the JetBrains Mono font. Python only uses the standard
library.

| File | What it does |
|---|---|
| `shot.py` | `python3 shot.py <name> <cols> "<command>" [max-lines]` runs the command on a pseudo-terminal with colour, settles the redrawn lines, and writes `<name>.svg` and `<name>.png` (a window frame around the text). Imported by the others |
| `shot2.py` | The same with typed answers fed to the program (`make(...)`), for commands that ask questions |
| `aur.py` | Captures `emrac install <aur-package>` up to the PKGBUILD review, answers by the prompt's **text**, and stops the process on a password prompt. Run it once per package: a declined review is still remembered |
| `demo.py` | Builds the typing demo: scenes of real output, a fake prompt typing each command, `demo_frames/` of one PNG per state, and a `demo_frames/f/` sequence at 20 per second |
| `sample/PKGBUILD` | A PKGBUILD that is bad on purpose, for `emrac audit` |
| `askpass.sh` | A `sudo` askpass helper using `zenity`, for running emrac from an automated session without handling a password |

To finish the GIF after `demo.py` (one frame per state, each with its own duration):

```sh
python3 - <<'EOF'
import glob, os
runs = []
for f in sorted(glob.glob("demo_frames/f/*.png")):
    t = os.path.basename(os.readlink(f))
    if runs and runs[-1][0] == t: runs[-1][1] += 1
    else: runs.append([t, 1])
with open("concat.txt", "w") as o:
    for t, n in runs: o.write(f"file 'demo_frames/{t}'\nduration {n/20:.3f}\n")
    o.write(f"file 'demo_frames/{runs[-1][0]}'\n")
EOF
ffmpeg -y -f concat -safe 0 -i concat.txt \
  -vf "scale=880:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=160:stats_mode=full[p];[b][p]paletteuse=dither=none:diff_mode=rectangle" \
  -fps_mode vfr -loop 0 demo.gif
```

Run `demo.py` from this folder: it looks for `sample/` next to it. It edits the
output on purpose in two places (the login name in the `emracf` title becomes `user`,
and the memory line reads `512 MiB / 31 GiB (2%)`); the second is cosmetic and should
be removed from the script if the demo is meant to show the real value.
