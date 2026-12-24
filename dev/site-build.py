#!/usr/bin/env python3
"""Builds the project site's pages from the files in `site/`.

    site/shell.html          the header, tabs, sidebar, footer, styles and scripts every page shares
    site/pages/<page>.html   the content of one page each (what goes inside its <main>)

These are what you edit by hand and what `dev/site-sync.py` keeps in step with the changelog.
This script puts a page's content into the shell and writes the page to the repo root, where
GitHub Pages serves it, with the shared `assets/site.css` and `assets/site.js`:

    python3 dev/site-build.py            write the pages, sitemap.xml and robots.txt
    python3 dev/site-build.py --check    exit 1, and say which, if a generated file is out of date
    python3 dev/site-build.py --root DIR work on another tree

Links of the form `#id` in a page's source are rewritten to point at the page that holds `id`.
To add a page, add a file to `site/pages/`, a line in PAGES and a tab. (`assemble` and `disassemble`
turn the files into one document and back; the first heading of each page file, `<h2 id="...">`,
is what the cut is made at.)
"""
import base64
import hashlib
import re
import sys
from pathlib import Path

BASE = "https://pardhuvarmax.github.io/emrac/"

# (id of the section's <h2> or None for the first, file, tab label, <title>, description)
PAGES = [
    (None, "index.html", "Home", "Emrac: an auditable, reversible package platform for Arch Linux",
     "Emrac is an auditable and reversible package management platform for Arch Linux: every change planned first, AUR recipes audited and built in a sandbox, every transaction recorded and reversible."),
    ("built", "available.html", "Available now", "Available now: what Emrac does today",
     "Everything Emrac can do today: everyday commands, matching pacman plans, safe AUR builds, undo and restore, health checks, and every command."),
    ("features", "planned.html", "Planned", "Planned features: Emrac",
     "The design goals of Emrac that are not built yet: source builds end to end, build profiles and queue, recovery, maintainer pipelines and a terminal interface."),
    ("source", "source-or-binary.html", "Source or binary", "Source or binary, decided per package: Emrac",
     "How Emrac scores each package for local compilation using build cost, expected gain, update frequency and dependency weight."),
    ("safety", "safety.html", "Safety", "Safety: transactions, layers and sandboxed builds in Emrac",
     "Every change is a transaction; four layers sit between a request and your system; a source build is a policy, not an accident."),
    ("maintainers", "maintainers.html", "Maintainers", "For AUR maintainers: Emrac",
     "What Emrac offers people who publish AUR packages: a pre-submit check, an upstream watcher and a safe push."),
    ("theming", "theming.html", "Theming", "Theming: Emrac",
     "Themes and backgrounds for the Emrac terminal interface, and how to write your own."),
    ("changes", "changes.html", "Changes", "Changes: Emrac slices, updates and releases",
     "Emrac's changelog by release and update slice: what changed, and when."),
    ("install", "download.html", "Download", "Download Emrac",
     "Install Emrac with the install script, from the AUR, with pacman or from source."),
]
# pages made by other scripts that belong in the tabs and the sitemap
EXTRA_TABS = [("rolling.html", "Rolling"), ("paper.html", "Paper")]

MARK = "<!--content-->"
NAV = re.compile(r'(<div id="nav">\s*<ul>\n)(.*?)(\n    <li class="push">)', re.S)


def split(source):
    m = re.search(r'<main id="top">\n', source)
    end = source.index("</main>")
    head, body, tail = source[: m.end()], source[m.end(): end], source[end:]
    marks = [(0, None)]
    for key, *_ in PAGES[1:]:
        at = body.index(f'<h2 id="{key}">')
        at = body.rindex("\n", 0, at) + 1  # from the start of the line, so the indentation stays with the heading
        marks.append((at, key))
    chunks = []
    for i, (at, key) in enumerate(marks):
        stop = marks[i + 1][0] if i + 1 < len(marks) else len(body)
        chunks.append(body[at:stop].rstrip() + "\n")
    return head, chunks, tail


def assemble(root):
    """The shell and the page files as one document (what site-sync.py edits)."""
    root = Path(root)
    shell = (root / "site" / "shell.html").read_text(encoding="utf-8")
    parts = [(root / "site" / "pages" / f).read_text(encoding="utf-8") for _, f, *_ in PAGES]
    return shell.replace(MARK, "\n".join(parts), 1)


def disassemble(root, text):
    """Write a document made by `assemble` back to the shell and the page files."""
    root = Path(root)
    head, chunks, tail = split(text)
    files = {"shell.html": head + MARK + tail}
    for (_, f, *_), chunk in zip(PAGES, chunks):
        files["pages/" + f] = chunk
    for name, body in files.items():
        p = root / "site" / name
        if not p.exists() or p.read_text(encoding="utf-8") != body:
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_text(body, encoding="utf-8")


def style_and_script(head, tail):
    css = re.search(r"<style>\n(.*?)</style>", head, re.S).group(1)
    js = re.search(r"<script>\n(.*?)</script>", tail, re.S).group(1)
    return css, js


def ids_of(text):
    return set(re.findall(r'\bid="([^"]+)"', text))


def build(root, given=None):
    given = given or {}
    source = assemble(root)
    head, chunks, tail = split(source)
    css, js = style_and_script(head, tail)
    out = {"assets/site.css": css, "assets/site.js": js}

    owner = {}  # id -> file
    for (key, fname, *_), chunk in zip(PAGES, chunks):
        for i in ids_of(chunk):
            owner[i] = fname
        if key:
            owner[key] = fname
    shell = ids_of(head) | ids_of(tail)

    def link(file_here):
        def fix(m):
            ident = m.group(1)
            if ident == "top":
                return 'href="#top"' if file_here == "index.html" else 'href="./"'
            there = owner.get(ident)
            if there is None or there == file_here or ident in shell:
                return m.group(0)
            return f'href="{there}#{ident}"'
        return fix

    def page_of(fname, title, desc, chunk, page_css=""):
        h = re.sub(r"<style>\n.*?</style>", '<link rel="stylesheet" href="assets/site.css">', head, flags=re.S)
        if page_css:
            h = h.replace("</head>", f'<style id="page-css">\n{page_css}\n</style>\n</head>', 1)
        h = re.sub(r"<title>.*?</title>", lambda _: f"<title>{title}</title>", h, count=1)
        canon = BASE if fname == "index.html" else BASE + fname
        h = h.replace(
            "</title>",
            f'</title>\n<meta name="description" content="{desc}">\n<link rel="canonical" href="{canon}">',
            1,
        )
        # the tabs: one link per page, the current one marked
        tabs = []
        for k2, f2, l2, *_ in PAGES:
            href = "./" if f2 == "index.html" else f2
            cur = ' class="cur" aria-current="page"' if f2 == fname else ""
            tabs.append(f'    <li><a{cur} href="{href}">{l2}</a></li>')
        for f2, l2 in EXTRA_TABS:
            cur = ' class="cur" aria-current="page"' if f2 == fname else ""
            tabs.append(f'    <li><a{cur} href="{f2}">{l2}</a></li>')
        h = NAV.sub(lambda m: m.group(1) + "\n".join(tabs) + m.group(3), h, count=1)
        t = re.sub(r"<script>\n.*?</script>", '<script src="assets/site.js"></script>', tail, flags=re.S)
        page = h + chunk + t
        if fname == "index.html":
            page = page.replace('<main id="top">', '<main id="top" class="home">', 1)  # the home page's watermark
        return re.sub(r'href="#([A-Za-z0-9_-]+)"', link(fname), page)

    for (key, fname, label, title, desc), chunk in zip(PAGES, chunks):
        out[fname] = page_of(fname, title, desc, chunk)

    # the pages that other scripts write (rolling builds, the paper): their content is kept
    # between markers, and wrapped again here so the header, tabs and sidebar are always current
    for fname, _label in EXTRA_TABS:
        f = root / fname
        if fname in given:
            old = given[fname]
        elif f.exists():
            old = f.read_text(encoding="utf-8")
        else:
            continue
        body = re.search(r"<!--page:start-->.*<!--page:end-->", old, re.S)
        if not body:
            continue
        title = re.search(r"<title>(.*?)</title>", old, re.S).group(1)
        d = re.search(r'<meta name="description" content="([^"]*)"', old)
        css = re.search(r'<style id="page-css">\n(.*?)\n</style>', old, re.S)
        out[fname] = page_of(fname, title, d.group(1) if d else "", body.group(0) + "\n", css.group(1) if css else "")

    # inline pictures (data: URIs) become files, so a page does not carry them again each time
    pics = {}
    DATA = re.compile(r"data:image/png;base64,([A-Za-z0-9+/=]+)")

    def lift(prefix):
        def sub(m):
            raw = base64.b64decode(m.group(1))
            name = "img/" + hashlib.sha1(raw).hexdigest()[:10] + ".png"
            pics["assets/" + name] = raw
            return prefix + name
        return sub

    for name in list(out):
        if name.endswith(".css"):
            out[name] = DATA.sub(lift(""), out[name])
        elif name.endswith(".html"):
            out[name] = DATA.sub(lift("assets/"), out[name])
    out.update(pics)

    urls = [BASE if f == "index.html" else BASE + f for _, f, *_ in PAGES] + [BASE + f for f, _ in EXTRA_TABS]
    out["sitemap.xml"] = (
        '<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n'
        + "".join(f"  <url><loc>{u}</loc></url>\n" for u in urls)
        + "</urlset>\n"
    )
    out["robots.txt"] = f"User-agent: *\nAllow: /\n\nSitemap: {BASE}sitemap.xml\n"
    return out


def extra_page(root, fname, title, desc, content, page_css=""):
    """The whole page for a page another script writes (`content` goes between the markers)."""
    wrapped = f"<title>{title}</title>"
    if desc:
        wrapped += f'\n<meta name="description" content="{desc}">'
    if page_css:
        wrapped += f'\n<style id="page-css">\n{page_css}\n</style>'
    wrapped += f"\n<!--page:start-->\n{content}\n<!--page:end-->\n"
    return build(Path(root), {fname: wrapped})[fname]


def main(argv):
    root = Path(__file__).resolve().parent.parent
    if "--root" in argv:
        root = Path(argv[argv.index("--root") + 1])
    out = build(root)
    stale = []
    for name, text in out.items():
        p = root / name
        data = text if isinstance(text, bytes) else text.encode("utf-8")
        if not p.exists() or p.read_bytes() != data:
            stale.append(name)
            if "--check" not in argv:
                p.parent.mkdir(parents=True, exist_ok=True)
                p.write_bytes(data)
    if stale:
        print(("out of date: " if "--check" in argv else "written: ") + ", ".join(stale))
        return 1 if "--check" in argv else 0
    print("site pages are up to date")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
