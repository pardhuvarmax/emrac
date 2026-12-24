#!/usr/bin/env python3
"""Writes paper.html, the project page's page for the technical paper, from the LaTeX in paper/.

The abstract, the keywords, the chapter list, the release the paper describes and the author line come
from the .tex files; the page count and the cover image come from the compiled PDF. Nothing on the page
is typed by hand, so it cannot disagree with the paper. `.github/workflows/paper.yml` runs it after the
PDF is built.

  dev/paper-page.py              write paper.html and paper/cover.png
  dev/paper-page.py --self-test  check the LaTeX reading on fixed text and on the real sources
"""
import html
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PAPER = ROOT / "paper"
PDF = "paper/Emrac-Technical-Document.pdf"
LIGHT = "paper/Emrac-Technical-Document-light.pdf"
SOURCE_URL = "https://github.com/pardhuvarmax/emrac/tree/main/paper"


def tex_inline(s):
    """A piece of LaTeX prose as HTML: the few commands the paper uses, the rest dropped."""
    s = s.replace("\\&", "\x00AMP").replace("\\%", "%").replace("\\_", "_").replace("\\#", "#").replace("\\$", "$")
    s = html.escape(s, quote=False)
    s = re.sub(r"\\textperiodcentered\{\}", "\u00b7", s)
    s = re.sub(r"\\(?:code|texttt)\{([^{}]*)\}", r"<code>\1</code>", s)
    s = re.sub(r"\\textbf\{([^{}]*)\}", r"<b>\1</b>", s)
    s = re.sub(r"\\(?:emph|textit)\{([^{}]*)\}", r"<i>\1</i>", s)
    s = s.replace("\\,", "\u202f").replace("~", "\u00a0")
    s = s.replace("---", "\u2014").replace("--", "\u2013")
    s = re.sub(r"``(.*?)''", "\u201c\\1\u201d", s)
    s = s.replace("\\\\", " ")
    s = re.sub(r"\\[a-zA-Z]+\*?\{([^{}]*)\}", r"\1", s)  # an unknown command: keep its argument
    s = re.sub(r"\\[a-zA-Z]+\*?", "", s)
    s = s.replace("{", "").replace("}", "")
    return s.replace("\x00AMP", "&amp;").strip()


def abstract(main):
    m = re.search(r"\\chapter\*\{Abstract\}(.*?)\\vspace\{", main, re.S)
    if not m:
        return []
    body = "\n".join(l for l in m.group(1).splitlines() if not l.lstrip().startswith(("\\addcontentsline", "\\markboth", "%")))
    return [tex_inline(" ".join(p.split())) for p in re.split(r"\n\s*\n", body) if p.strip()]


def keywords(main):
    m = re.search(r"\\begin\{keybox\}\[Keywords\](.*?)\\end\{keybox\}", main, re.S)
    if not m:
        return []
    return [tex_inline(" ".join(k.split())) for k in m.group(1).split("\\textperiodcentered{}") if k.strip()]


def chapters(main, folder):
    """(number, letter or None, title) in book order, from the \\input lines of the main file; chapters
    after \\appendix are lettered."""
    out, n, app = [], 0, None
    for line in main.splitlines():
        if line.startswith("\\appendix"):
            app = 0
            continue
        m = re.match(r"\\input\{([^}]+)\}", line)
        if not m:
            continue
        f = folder / (m.group(1) + ".tex")
        if not f.exists():
            continue
        first = next((l for l in f.read_text(encoding="utf-8").splitlines() if l.startswith("\\chapter")), None)
        m = re.match(r"\\chapter(\*?)\{(.*)\}\s*$", first or "")
        if not m:
            continue
        if m.group(1):
            out.append((None, tex_inline(m.group(2))))
        elif app is not None:
            app += 1
            out.append((chr(64 + app), tex_inline(m.group(2))))
        else:
            n += 1
            out.append((n, tex_inline(m.group(2))))
    return out


def title_page(main):
    """Title, subtitle, release line, author, affiliation (each None if it is not found)."""
    def find(pattern):
        m = re.search(pattern, main, re.S)
        return tex_inline(" ".join(m.group(1).split())) if m else None
    return {
        "title": find(r"\\color\{tphead\}\s*([^}\\]*?)\}\\\\\[5mm\]"),
        "subtitle": find(r"\\color\{tptext\}\s*(.*?)\}\s*\};"),
        "release": find(r"bfseries Release &\s*(.*?)\\\\"),
        "author": find(r"\\Large\\color\{tphead\}\s*([^}]*)\}"),
        "affiliation": find(r"\\small\\color\{tpmuted\}\s*(.*?)\}\s*\};"),
    }


def pdf_pages(pdf):
    try:
        out = subprocess.run(["pdfinfo", str(pdf)], capture_output=True, text=True, check=True).stdout
        return int(re.search(r"^Pages:\s+(\d+)", out, re.M).group(1))
    except Exception:
        return None


def make_cover(pdf, out):
    try:
        subprocess.run(["pdftoppm", "-png", "-r", "60", "-f", "1", "-l", "1", "-singlefile", str(pdf), str(out.with_suffix(""))],
                       check=True, capture_output=True)
        return out.exists()
    except Exception:
        return False


def human(n):
    return f"{n / 1048576:.1f}\u00a0MiB" if n >= 1048576 else f"{n / 1024:.0f}\u00a0KiB"


CSS = """.sub{font-size:15px;color:var(--text);margin:.2em 0 1em}
.top{display:grid;grid-template-columns:minmax(0,230px) 1fr;gap:28px;align-items:start;margin-top:14px}
.cover{display:block;width:100%;height:auto;border:1px solid var(--line);background:var(--box)}
.top dl{margin:.6em 0 1.2em;display:grid;grid-template-columns:max-content 1fr;gap:3px 16px}.top dt{color:var(--muted)}.top dd{margin:0;color:var(--head)}
.btns{display:flex;flex-wrap:wrap;gap:10px;margin:14px 0 0}
.chips{display:flex;flex-wrap:wrap;gap:6px;margin:.4em 0}.chips span{border:1px solid var(--line);background:var(--box);padding:1px 9px;font-size:12.5px}
ol.toc{padding-left:0;list-style:none;columns:2;column-gap:32px;margin:.4em 0}ol.toc li{break-inside:avoid;padding:2px 0}ol.toc b{display:inline-block;width:1.9em;color:var(--muted);font-weight:600}
.abs p{max-width:78ch}.muted{color:var(--muted)}
@media (max-width:760px){.top{grid-template-columns:1fr}.cover{max-width:230px}ol.toc{columns:1}}"""


def render(meta, abs_paras, kws, chaps, pages, size, light_size, has_cover):
    title = meta.get("title") or "Technical Document"
    rows = []
    if meta.get("release"):
        rows.append(("Describes", meta["release"]))
    if meta.get("author"):
        rows.append(("Author", meta["author"]))
    if meta.get("affiliation"):
        rows.append(("Affiliation", meta["affiliation"]))
    if pages:
        rows.append(("Length", f"{pages}\u00a0pages, A4"))
    dl = "".join(f"<dt>{html.escape(k)}</dt><dd>{v}</dd>" for k, v in rows)
    cover = '<img class="cover" src="paper/cover.png" alt="The cover of the Emrac technical document">' if has_cover else ""
    toc = "\n".join(
        f"<li><b>{n if n else ''}</b>{t}</li>" for n, t in chaps
    )
    kw = "".join(f"<span>{k}</span>" for k in kws)
    abs_html = "\n".join(f"<p>{p}</p>" for p in abs_paras)
    light = (f'<a class="btn" href="{LIGHT}">Print version (light), {human(light_size)}</a>' if light_size else "")
    desc = html.escape(re.sub('<[^>]+>', '', meta.get('subtitle') or ''))
    content = f"""<h2>Emrac: {title}</h2>
<p class="sub">{meta.get('subtitle') or ''}</p>
<div class="top">
{cover}
<div>
<dl>{dl}</dl>
<div class="btns"><a class="btn" href="{PDF}">Download the PDF, {human(size)}</a>{light}<a class="btn alt" href="{SOURCE_URL}">LaTeX source</a></div>
</div>
</div>

<h3>Abstract</h3>
<div class="abs">
{abs_html}
</div>
<div class="chips">{kw}</div>

<h3>Contents</h3>
<ol class="toc">
{toc}
</ol>

<h3>About this document</h3>
<p class="muted">The paper is written in LaTeX and kept in the project's repository (<a href="{SOURCE_URL}">paper/</a>). A workflow compiles it with XeLaTeX whenever its source changes and publishes the PDF, and this page is written from the same source, so the abstract, the contents and the numbers here are those of the file you download. What it says about the software is as of the release named above; the <a href="changes.html">change list</a> on the project page is current.</p>"""
    return _site_build().extra_page(ROOT, "paper.html", f"Emrac: {html.escape(title)}", desc, content, CSS)


def _site_build():
    import importlib.util
    spec = importlib.util.spec_from_file_location("site_build", ROOT / "dev" / "site-build.py")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def build():
    main = (PAPER / "emrac.tex").read_text(encoding="utf-8")
    pdf = ROOT / PDF
    light = ROOT / LIGHT
    has_cover = make_cover(pdf, PAPER / "cover.png") if pdf.exists() else (PAPER / "cover.png").exists()
    page = render(title_page(main), abstract(main), keywords(main), chapters(main, PAPER),
                  pdf_pages(pdf) if pdf.exists() else None,
                  pdf.stat().st_size if pdf.exists() else 0,
                  light.stat().st_size if light.exists() else 0, has_cover)
    (ROOT / "paper.html").write_text(page, encoding="utf-8")
    print(f"wrote paper.html ({len(chapters(main, PAPER))} chapters)")


def self_test():
    assert tex_inline("1\\,500 packages & \\code{pacman} is \\textbf{fast} and \\emph{safe}; 50\\%") == \
        "1\u202f500 packages &amp; <code>pacman</code> is <b>fast</b> and <i>safe</i>; 50%", tex_inline("1\\,500 packages & \\code{pacman} is \\textbf{fast} and \\emph{safe}; 50\\%")
    assert tex_inline("a \\textperiodcentered{} b") == "a \u00b7 b"
    assert tex_inline("``quoted'' --- and -- <tag>") == "\u201cquoted\u201d \u2014 and \u2013 &lt;tag&gt;"
    assert tex_inline("\\unknown{kept} text\\relax") == "kept text"
    assert "<script>" not in tex_inline("<script>alert(1)</script>")
    main = ("\\chapter*{Abstract}\n\\addcontentsline{toc}{chapter}{Abstract}\n\nFirst para with \\code{x}.\n\nSecond.\n\n\\vspace{6mm}\n"
            "\\begin{keybox}[Keywords]\nA \\textperiodcentered{} B\n\\end{keybox}\n\\input{c1}\n\\input{c2}\n\\input{refs}\n")
    assert abstract(main) == ["First para with <code>x</code>.", "Second."], abstract(main)
    assert keywords(main) == ["A", "B"]
    import tempfile
    with tempfile.TemporaryDirectory() as t:
        d = Path(t)
        (d / "c1.tex").write_text("\\chapter{One \\& Two}\n")
        (d / "c2.tex").write_text("\\chapter{Three}\n")
        (d / "refs.tex").write_text("\\chapter*{References}\n")
        assert chapters(main, d) == [(1, "One &amp; Two"), (2, "Three"), (None, "References")]
        (d / "a1.tex").write_text("\\chapter{Commands}\n")
        assert chapters(main + "\\appendix\n\\input{a1}\n", d)[-1] == ("A", "Commands")
    # the real paper
    real = (PAPER / "emrac.tex").read_text(encoding="utf-8")
    ch = chapters(real, PAPER)
    assert len([c for c in ch if isinstance(c[0], int)]) >= 10 and ch[0] == (1, "Introduction") and (None, "References") in ch, ch
    assert len(abstract(real)) >= 2 and "Emrac" in " ".join(abstract(real))
    meta = title_page(real)
    assert meta["title"] == "Technical Document" and "Pardhu" in (meta["author"] or ""), meta
    assert re.search(r"r\d+", meta["release"] or ""), meta
    assert len(keywords(real)) >= 4
    page = render(meta, abstract(real), keywords(real), ch, 54, 1382791, 1300000, True)
    assert "Download the PDF" in page and "paper/cover.png" in page and page.count("<li><b>") == len(ch)
    print("paper-page self-test ok")


if __name__ == "__main__":
    if "--self-test" in sys.argv:
        self_test()
    else:
        build()
