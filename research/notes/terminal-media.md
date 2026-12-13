# Screenshots and the typing demo, made from real output

How the images in the README were made (2026-12-13), what each choice was for, and
what did not work. The scripts are in
[`../tools/terminal-media/`](../tools/terminal-media).

## Goal

Pictures of emrac that are clean (no desktop around them, no personal data), always
look the same, and show **real** output, not a mock-up. Grabbing the desktop with a
screenshot tool was ruled out: it would catch whatever else is on screen.

## Method

1. **Capture real output with colour.** Run the command inside `script -qec "stty cols
   100 rows 50; <command>" /dev/null`. That gives emrac a pseudo-terminal, so it
   draws as it does for a person (true colour, boxes, spinners). Environment:
   `TERM=xterm-256color COLORTERM=truecolor`.
2. **Settle the output.** emrac redraws its spinner line with `\r` and `ESC[2K`;
   a small terminal model keeps what is left on each line, tracks bold, dim and
   24-bit colour, and wraps at the terminal width. A rough strip of escape codes is
   not enough.
3. **Draw it.** One SVG `<text>` per character at a fixed grid position (so text lines
   up whatever font a viewer has), dim as a blend with the background, a window frame
   with three dots, then `rsvg-convert -z 2` to PNG. Font: JetBrains Mono.
4. **Group.** ImageMagick appends several images into one per theme (`magick a.png
   b.png -resize 1000x -bordercolor none -border 16 -background none -append`), on a
   transparent background so it suits light and dark pages.
5. **The demo.** Each scene is a real capture. A fake prompt types the command a
   character at a time with a block cursor; the output then appears a line at a time;
   a hold, then the screen clears. One image per **state** (not per frame), each with
   its own duration, joined by `ffmpeg` with the concat demuxer into a GIF with a
   160-colour palette.

## What the demo and the screenshots change from the raw output

Stated so nobody takes them for exact:

- the login name in `emrac emracf`'s title line is shown as `user` (`$USER` is read
  at run time, it is not written into the scripts);
- the memory line of `emracf` in both the screenshot and the demo reads `512 MiB /
  31 GiB (2%)`, by request; it is not a measurement;
- long outputs are cropped: the package list of `upgrade --dry-run` (a `⋮` row), the
  first results of `search`, the middle of a PKGBUILD, the first rows of `news`;
- the AUR maintainer's name and e-mail in a PKGBUILD header are blanked;
- the `audit` example runs on a sample PKGBUILD that is bad on purpose
  ([`sample/PKGBUILD`](../tools/terminal-media/sample/PKGBUILD)): a base64 payload
  and `curl | bash`.

## Findings

- **GIF size.** Writing every frame (704 frames at 20 per second) gave 25 MB. One
  frame per distinct state with its own delay (about 210 frames) gave 3.0 to 3.3 MB.
  A 64-colour palette made the colour swatch in `emracf` muddy; 160 colours with
  `palettegen=stats_mode=full` fixed it.
- **gifski** from the nix profile failed to start (`libXext.so.6` missing); `ffmpeg`
  does the same job.
- **GitHub README paths.** A root-relative path such as `/assets/demo.gif` is rewritten
  by GitHub to `/<owner>/<repo>/raw/main/assets/demo.gif`; the files answered 200
  with the right content type, and the GIF carries `data-animated-image`. Such paths
  do not resolve outside github.com (a package page, a mirror).
- **Headless Firefox for page screenshots** (`firefox --headless --screenshot`) does
  nothing when another Firefox owns the default profile; give it a throwaway
  `--no-remote --profile <dir>`.
- **What a wide page looked like.** The site's layout was capped at 1020 px, leaving
  about 600 px empty at each side of a 2286 px window, and its side column ended while
  the main column went on. Fix: a fluid width (`--maxw`, `--gut`), a sticky side
  column, a reading width for prose and one first-column width for the tables.
  The page was checked at 2286, 1440 and 600 px; scrolling behaviour of the sticky
  column was not seen in a static screenshot.

## Running it

See the README in the tools folder. In short: `python3 shot.py <name> <cols> "<command>"
[max lines]` makes one image; `python3 demo.py` renders the demo's frames and states;
the last step (`ffmpeg`) is in the tools README.
