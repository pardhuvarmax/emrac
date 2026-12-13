"""Refreshes the "Try the planner" box of index.html with real emrac output.

For each package it runs `emrac install <package>` on a pseudo-terminal, answers by the
prompt's text (never by timing), declines at "Proceed with installation?" so nothing is
installed, keeps the output up to that prompt, and writes it as HTML with emrac's own
colours between the markers in index.html:

    /* planner:data:start */ ... /* planner:data:end */

Run from this folder:  python3 planner_html.py ../../../index.html ripgrep gimp

Only packages that are not installed make a plan worth showing. The process is killed if
anything asks for a password (it should not: declining needs no root).
"""
import html
import json
import os
import re
import select
import subprocess
import sys
import time

import shot

COLS = 96
TERM_BG = (12, 14, 17)  # the planner's own dark background, so a dim colour is mixed with it
PROMPT = "Proceed with installation? [Y/n]"


def capture(pkg):
    p = subprocess.Popen(
        ["script", "-qec", f"stty cols {COLS} rows 60; emrac install {pkg}", "/dev/null"],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        env={"PATH": "/usr/bin:/usr/sbin:/bin", "HOME": os.environ["HOME"], "TERM": "xterm-256color",
             "COLORTERM": "truecolor", "LANG": "en_US.UTF-8"},
    )
    buf = b""
    sent = False
    t0 = time.time()
    while time.time() - t0 < 90:
        ready, _, _ = select.select([p.stdout], [], [], 0.5)
        if ready:
            data = os.read(p.stdout.fileno(), 65536)
            if not data:
                break
            buf += data
        text = re.sub(rb"\x1b\[[0-9;?]*[A-Za-z]", b"", buf).decode("utf8", "replace")
        if "assword" in text:
            p.kill()
            raise SystemExit(f"{pkg}: something asked for a password; stopped")
        if PROMPT in text and not sent:
            sent = True
            time.sleep(0.4)
            p.stdin.write(b"n\n")
            p.stdin.flush()
            time.sleep(1.5)
            break
    p.kill()
    if not sent:
        raise SystemExit(f"{pkg}: never reached the confirmation prompt")
    return buf.decode("utf8", "replace")


def to_html(lines):
    mix = lambda c, f: tuple(int(c[i] * f + TERM_BG[i] * (1 - f)) for i in range(3))
    out = []
    for line in lines:
        runs, cur, key = [], "", None
        for ch, fg, bold, dim in line:
            k = (fg, bold, dim)
            if k != key and cur:
                runs.append((key, cur))
                cur = ""
            key = k
            cur += ch
        if cur:
            runs.append((key, cur))
        parts = []
        for (fg, bold, dim), text in runs:
            t = html.escape(text.rstrip("\n"), quote=False)
            style = []
            if fg:
                c = mix(fg, 0.6) if dim else fg
                style.append("color:#%02x%02x%02x" % c)
            elif dim:
                style.append("color:#%02x%02x%02x" % mix((198, 204, 212), 0.55))
            if bold:
                style.append("font-weight:700")
            parts.append(f'<span style="{";".join(style)}">{t}</span>' if style else t)
        out.append("".join(parts))
    return "\n".join(out)


def sample(pkg):
    lines = shot.parse(capture(pkg), COLS)
    text = lambda l: "".join(c[0] for c in l)
    # up to and including the question; what follows is the answer
    end = next(i for i, l in enumerate(lines) if PROMPT in text(l))
    lines = lines[: end + 1]
    # the question line ends with the typed answer: drop it, the cursor goes there
    q = lines[-1]
    cut = text(q).index(PROMPT) + len(PROMPT)
    lines[-1] = q[:cut]
    while lines and not text(lines[0]).strip():
        lines.pop(0)
    head = f'<span style="color:#1793d1">$</span> emrac install {html.escape(pkg)}\n\n'
    return head + to_html(lines) + ' <span class="cur"></span>'


def main():
    page, pkgs = sys.argv[1], sys.argv[2:]
    data = {p: sample(p) for p in pkgs}
    block = "/* planner:data:start */\n  var PLANS = " + json.dumps(data, ensure_ascii=False) + ";\n  /* planner:data:end */"
    s = open(page, encoding="utf-8").read()
    pat = re.compile(r"/\* planner:data:start \*/.*?/\* planner:data:end \*/", re.S)
    if not pat.search(s):
        raise SystemExit("markers not found in " + page)
    open(page, "w", encoding="utf-8").write(pat.sub(lambda m: block, s))
    print("updated", page, {p: len(v) for p, v in data.items()})


if __name__ == "__main__":
    main()
