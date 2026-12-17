#!/usr/bin/env python3
"""Keeps what follows from the changelog, `releases.json` and the test list in step.

The project pages (`site/shell.html` and `site/pages/`, which `dev/site-build.py` builds the site from), the README, `FEATURE_STATUS.rst` and `docs/feats/feats.md`
carry numbers and lists that used to be edited by hand with every slice and every release.
This script derives them, so a new `## Slice uNN (after rK) - date - title` entry in
`CHANGELOG.md`, a new release in `releases.json` or a new count in the test list is enough.

    python3 dev/site-sync.py             write what changed
    python3 dev/site-sync.py --check     exit 1, and say what, if anything would change
    python3 dev/site-sync.py --self-test try a new slice and a new release on a scratch copy
    python3 dev/site-sync.py --root DIR  work on another tree

What it keeps current:

  with every slice (in the cycle after the newest release, rK)
    * a row in the "After rK" drawer of the page for each changelog slice that has none (the
      text is the changelog heading's title; a row that is already there is never rewritten, so
      a hand-written summary stays) and the drawer's counter;
    * "the <thirty-five> that came after it", `u1-uN` in the sidebar, `u1` to `uN` in
      FEATURE_STATUS.rst and docs/feats/feats.md;
  with the command list (crates/emrac-cli/src/cli.rs)
    * the "Every command" table at the end of "Available now": every command that is not hidden, in
      the groups `emrac --help` shows, with the first sentence of its doc comment and its aliases;
    * the sentence at the top of that section ("Release rN is tagged, and N updates have followed it");
  with the test list
    * "N automated tests run on every change" in the README and the page;
  with every release (a stable `rN` in releases.json)
    * the sidebar's "Release rN" and the Download paragraph;
    * the "After r(N-1)" drawer becomes the rN drawer, with a release row from releases.json,
      a new empty "After rN" drawer opens, and the sidebar's list gains the rN entry.

  with every release, also in the README's status paragraph
    * the slice, version, date and release-notes link in its first sentence, and the pointer to
      the previous release's notes;

What stays by hand: the prose of a release's notes, what the README's status paragraph says r(N)
added, and the sidebar's longer descriptions. The script says so when a release changes something it cannot
reword.
"""
import html
import json
import re
import shutil
import sys
import tempfile
from pathlib import Path

DASH = "—"
SLICE = re.compile(
    r"^## Slice u(\d+) \(after (r\d+)\) " + DASH + r" (\d{4}-\d{2}-\d{2}) " + DASH + r" (.+)$", re.M
)
DRAWER = re.compile(
    r'(?P<head><details open><summary><span>After (?P<after>r\d+) <small>toward (?P<toward>r\d+), '
    r'in progress</small></span><em>)(?P<n>\d+)(?P<tail></em></summary>)'
)
ONES = "zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen " \
       "fifteen sixteen seventeen eighteen nineteen".split()
TENS = "_ _ twenty thirty forty fifty sixty seventy eighty ninety".split()
ORDINALS = "zeroth first second third fourth fifth sixth seventh eighth ninth tenth".split()


def words(n):
    if n < 20:
        return ONES[n]
    if n < 100:
        return TENS[n // 10] + ("-" + ONES[n % 10] if n % 10 else "")
    return str(n)


def ordinal(n):
    return ORDINALS[n] if n < len(ORDINALS) else f"{n}th"


SRC = "site/source.html"  # not a file: the shell and the page files in `site/`, as one document


def _site_build():
    import importlib.util
    spec = importlib.util.spec_from_file_location("site_build", Path(__file__).resolve().parent / "site-build.py")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def read(root, name):
    if name == SRC:
        return _site_build().assemble(root)
    return (root / name).read_text(encoding="utf-8")


def state(root):
    """What the other files have to agree with."""
    log = read(root, "CHANGELOG.md")
    releases = json.loads(read(root, "releases.json"))["releases"]
    numbered = [r for r in releases if r.get("channel") == "stable" and re.fullmatch(r"r\d+", r["tag"])]
    numbered.sort(key=lambda r: int(r["tag"][1:]))
    latest = numbered[-1]
    previous = numbered[-2] if len(numbered) > 1 else None
    slices = {}
    for m in SLICE.finditer(log):
        if m.group(2) == latest["tag"]:
            slices[int(m.group(1))] = (m.group(3), m.group(4))
    total = re.search(r"\*\*Automated total\*\*\s*\n\s*-\s*\n\s*-\s*\*\*(\d+)\*\*", read(root, "docs/tests/emrac-tests.rst"))
    return {
        "latest": latest,
        "previous": previous,
        "releases": numbered,
        "slices": slices,
        "top": max(slices) if slices else 0,
        "tests": int(total.group(1)) if total else None,
    }


def cli_commands(root):
    """[(group, [(name, aliases, description)])] read from cli.rs: the `GROUPS` list and the doc comment,
    `#[command(name = ..., visible_alias = ...)]` and `hide` of each variant of `Commands`."""
    src = read(root, "crates/emrac-cli/src/cli.rs")
    groups = []
    block = src[src.index("pub const GROUPS"):]
    block = block[: block.index("];\n\n")]
    for g in re.finditer(r'\(\s*"([^"]+)",\s*&\[(.*?)\],?\s*\)', block, re.S):
        groups.append((g.group(1), re.findall(r'"([^"]+)"', g.group(2))))
    body = src[src.index("pub enum Commands {") + len("pub enum Commands {"):]
    found = {}
    doc, attrs = [], []
    depth = 0
    for line in body.split("\n"):
        if depth == 0 and line.startswith("}"):
            break
        if depth == 0 and line.startswith("    ///"):
            doc.append(line.strip()[3:].strip())
        elif depth == 0 and line.startswith("    #["):
            attrs.append(line.strip())
        elif depth == 0 and re.match(r"    [A-Z]\w*", line):
            variant = re.match(r"    ([A-Z]\w*)", line).group(1)
            text = " ".join(attrs)
            name = re.search(r'name = "([^"]+)"', text)
            name = name.group(1) if name else re.sub(r"(?<!^)(?=[A-Z])", "-", variant).lower()
            if "hide = true" not in text:
                aliases = re.findall(r'visible_alias = "([^"]+)"', text)
                first = []
                for d in doc:
                    if not d:
                        break
                    first.append(d)
                para = " ".join(first)
                sentence = re.split(r"(?<=[.:])\s", para, maxsplit=1)[0].rstrip(".:")
                found[name] = (aliases, sentence)
            doc, attrs = [], []
        # the body of a struct variant is its fields, not more commands
        depth += line.count("{") - line.count("}")
        if depth == 0 and line.strip() in ("},", "}"):
            doc, attrs = [], []
    unknown = [n for _, names in groups for n in names if n not in found]
    if unknown:
        # a name in GROUPS that is not a command (or is hidden): say so, rather than leave it off the page
        raise SystemExit(f"site-sync: cli.rs lists {unknown} in GROUPS but they are not visible commands")
    out = []
    placed = set()
    for title, names in groups:
        rows = [(n, *found[n]) for n in names if n in found]
        placed.update(n for n, *_ in rows)
        if rows:
            out.append((title, rows))
    rest = [(n, *found[n]) for n in found if n not in placed]
    if rest:
        out.append(("Other", rest))
    return out


def commands_table(root):
    groups = cli_commands(root)
    total = sum(len(rows) for _, rows in groups)
    lines = [
        f"<p>Every command the program has today, read from its own command list ({total} of them; "
        "<code>emrac &lt;command&gt; --help</code> says more).</p>",
        '<table class="box resp">',
        "    <tbody>",
    ]
    for title, rows in groups:
        lines.append(f'      <tr><td colspan="2"><b>{html.escape(title)}</b></td></tr>')
        for name, aliases, text in rows:
            names = f"<code>{html.escape(name)}</code>" + "".join(f" / <code>{html.escape(a)}</code>" for a in aliases)
            lines.append(f"      <tr><td>{names}</td><td>{row_text(text)}.</td></tr>")
    lines += ["    </tbody>", "  </table>"]
    return lines[0] + "\n  " + "\n".join(lines[1:])


def row_text(title):
    """A changelog title as page text: `code` spans become <code>."""
    parts = re.split(r"`([^`]*)`", title)
    out = []
    for i, part in enumerate(parts):
        esc = html.escape(part, quote=False)
        out.append(f"<code>{esc}</code>" if i % 2 else esc)
    return "".join(out)


def slice_row(tag, num, date, title):
    return (
        f'        <tr><td><b class="k-u">u{num}</b> <small>since {tag}</small></td><td>{date}</td>'
        f"<td>{row_text(title)}</td></tr>\n"
    )


def drawer_bounds(page, start):
    end = page.index("</details>", start) + len("</details>")
    return start, end


def count_rows(block):
    return block.count("<tr><td>")


def empty_drawer(after, toward):
    # starts where the old drawer started (after its indentation); ends ready for the next one
    return (
        f'<details open><summary><span>After {after} <small>toward {toward}, in progress</small></span>'
        f"<em>0</em></summary>\n"
        '      <table class="resp">\n'
        "        <thead><tr><th>Slice</th><th>Date</th><th>Change</th></tr></thead>\n"
        "        <tbody>\n"
        "        </tbody>\n"
        "      </table>\n"
        "    </details>\n    "
    )


def on_release(page, st, notes):
    """The in-progress drawer is for a release that now exists: close it and open the next."""
    latest = st["latest"]
    m = DRAWER.search(page)
    if not m or m.group("toward") != latest["tag"]:
        return page
    start, end = drawer_bounds(page, m.start())
    block = page[start:end]
    n = int(latest["tag"][1:])
    release_row = (
        f'        <tr><td><b class="k-r"><a href="{html.escape(latest["url"])}">{latest["tag"]}</a></b></td>'
        f'<td>{latest["date"]}</td><td>{row_text(latest["summary"])}</td></tr>\n'
    )
    closed = block.replace(m.group(0), f'<details><summary><span>{latest["tag"]} <small>released {latest["date"]}</small></span><em>{0}</em></summary>', 1)
    closed = closed.replace("        <tbody>\n", "        <tbody>\n" + release_row, 1)
    closed = re.sub(r"<em>0</em></summary>", f"<em>{count_rows(closed)}</em></summary>", closed, count=1)
    page = page[:start] + empty_drawer(latest["tag"], f"r{n + 1}") + closed + page[end:]
    notes.append(f"the page: the 'After {m.group('after')}' drawer is now the {latest['tag']} drawer, and a new one is open")

    # the sidebar's list of releases
    prev_top = int(m.group("n")) - 1  # rows before the release row (informational)
    items = list(re.finditer(r'      <li><div class="kv"><b class="k-u">u1&ndash;u(\d+)</b><span>updates since ' + m.group("after") + r"</span></div>.*?</li>\n", page))
    if items:
        it = items[-1]
        top = int(it.group(1))
        fixed = it.group(0).replace(f"updates since {m.group('after')}", "updates", 1)
        entry = (
            f'      <li><div class="kv"><b class="k-r"><a href="{html.escape(latest["url"])}">{latest["tag"]}</a></b>'
            f"<span>{ordinal(n)} release</span></div><small>{m.group('after')} plus u1&ndash;u{top}</small></li>\n"
        )
        page = page[: it.start()] + fixed + entry + page[it.end():]
        notes.append(f"the page's sidebar: the {latest['tag']} entry was added ('{m.group('after')} plus u1-u{top}')")
    return page


def sync_page(page, st, notes):
    latest = st["latest"]
    tag, top = latest["tag"], st["top"]

    page = on_release(page, st, notes)

    # rows for the slices of this cycle that have none
    m = DRAWER.search(page)
    if m and m.group("after") == tag:
        start, end = drawer_bounds(page, m.start())
        block = page[start:end]
        have = {int(x) for x in re.findall(r'<b class="k-u">u(\d+)</b>', block)}
        missing = sorted(set(st["slices"]) - have, reverse=True)
        if missing:
            rows = "".join(slice_row(tag, k, *st["slices"][k]) for k in missing)
            first = block.index("        <tbody>\n") + len("        <tbody>\n")
            # newest first: a row goes above every older one
            block = block[:first] + rows + block[first:]
            for k in missing:
                notes.append(f"the page: a row for u{k} ('{st['slices'][k][1][:60]}')")
        m2 = DRAWER.search(block)
        block = block[: m2.start("n")] + str(count_rows(block)) + block[m2.end("n"):]
        page = page[:start] + block + page[end:]

    # the sentence at the top of "Available now"
    lead = f"Release <b>{tag}</b> is tagged"
    if top:
        lead += f", and {words(top)} update{'' if top == 1 else 's'} {'has' if top == 1 else 'have'} followed it"
    page = re.sub(
        r"Release <b>r\d+</b> is tagged[^;<]*; the sections marked <em>since r2</em> arrived with (?:it|release r3)\.",
        lambda _: lead + "; the sections marked <em>since r2</em> arrived with release r3.",
        page,
        count=1,
    )
    # the table of every command, between its markers
    marks = re.search(r"(<!-- sync:commands -->).*?(<!-- /sync:commands -->)", page, re.S)
    if marks and COMMANDS_ROOT[0] is not None:
        page = page[: marks.end(1)] + "\n  " + commands_table(COMMANDS_ROOT[0]) + "\n  " + page[marks.start(2):]

    # sidebar
    page = re.sub(r"<p>Release r\d+</p>", f"<p>Release {tag}</p>", page)
    page = re.sub(r"Emrac is at release r\d+\.", f"Emrac is at release {tag}.", page)
    if top:
        item = re.search(r'<b class="k-u">u1&ndash;u(\d+)</b><span>updates since ' + tag + "</span>", page)
        if item:
            page = page[: item.start(1)] + str(top) + page[item.end(1):]
        else:
            row = (
                f'      <li><div class="kv"><b class="k-u">u1&ndash;u{top}</b><span>updates since {tag}</span></div>'
                "<small>Each is in the Changes section below.</small></li>\n"
            )
            anchor = page.rfind("    </ul>\n  </div>\n", 0, page.index("<div class=\"bh\">Status"))
            if anchor != -1 and '<div class="bh">Releases</div>' in page:
                page = page[:anchor] + row + page[anchor:]
                notes.append(f"the page's sidebar: an 'updates since {tag}' entry was added")

    # the "Where it stands" sentence
    def where(match):
        base = f"including the updates that make up release {tag}"
        return base + (f" and the {words(top)} that came after it" if top else "")

    page = re.sub(
        r"including the updates that make up release r\d+(?: and the [a-z-]+ that came after it)?", where, page, count=1
    )
    if st["tests"]:
        page = re.sub(r"\d+ automated tests run on every change", f"{st['tests']} automated tests run on every change", page)
    return page


STATUS_HEAD = re.compile(
    r"Status: \*\*Slice r\d+\*\* \(version [\w.]+, released \d{4}-\d{2}-\d{2}; "
    r"the release notes are in \[`docs/releases/r\d+\.md`\]\(\./docs/releases/r\d+\.md\)\)"
)
PREVIOUS = re.compile(r"`r\d+` is in \[`docs/releases/r\d+\.md`\]\(\./docs/releases/r\d+\.md\)\.")


def sync_readme(text, st):
    r = st["latest"]
    text = STATUS_HEAD.sub(
        f"Status: **Slice {r['tag']}** (version {r['version']}, released {r['date']}; "
        f"the release notes are in [`docs/releases/{r['tag']}.md`](./docs/releases/{r['tag']}.md))",
        text,
        count=1,
    )
    p = st["previous"]
    if p:
        text = PREVIOUS.sub(f"`{p['tag']}` is in [`docs/releases/{p['tag']}.md`](./docs/releases/{p['tag']}.md).", text, count=1)
    if st["tests"]:
        text = re.sub(r"\d+ automated tests run on every change", f"{st['tests']} automated tests run on every change", text)
    return text


def sync_status(text, st):
    if st["top"]:
        text = re.sub(r"(update slices ``u1`` to ``u)\d+(``)", rf"\g<1>{st['top']}\2", text)
    return text


def sync_feats(text, st):
    if st["top"]:
        text = re.sub(r"(update slices `u1` to `u)\d+(`)", rf"\g<1>{st['top']}\2", text)
    return text


FILES = {
    SRC: None,
    "README.md": sync_readme,
    "FEATURE_STATUS.rst": sync_status,
    "docs/feats/feats.md": sync_feats,
}


COMMANDS_ROOT = [None]


def run(root, write):
    COMMANDS_ROOT[0] = root
    st = state(root)
    notes, changed = [], []
    for name, fn in FILES.items():
        old = read(root, name)
        new = sync_page(old, st, notes) if name == SRC else fn(old, st)
        if new != old:
            changed.append("site/" if name == SRC else name)
            if write:
                if name == SRC:
                    _site_build().disassemble(root, new)
                else:
                    (root / name).write_text(new, encoding="utf-8")
    return st, changed, notes


def self_test(root):
    """A new slice and a new release, tried on a scratch copy of this tree."""
    with tempfile.TemporaryDirectory() as tmp:
        scratch = Path(tmp)
        shutil.copytree(root / "site", scratch / "site")
        for name in [n for n in FILES if n != SRC] + ["CHANGELOG.md", "releases.json", "docs/tests/emrac-tests.rst", "crates/emrac-cli/src/cli.rs"]:
            (scratch / name).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(root / name, scratch / name)

        st, _, _ = run(scratch, write=True)  # bring the copy in step first
        _, changed, _ = run(scratch, write=True)
        assert not changed, f"a second run changed {changed}"

        # 1. a new slice
        n = st["top"] + 1
        log = read(scratch, "CHANGELOG.md")
        entry = f"## Slice u{n} (after {st['latest']['tag']}) {DASH} 2030-01-02 {DASH} A `new` thing is here\n\nBody.\n\n"
        first = log.index("## Slice u")
        (scratch / "CHANGELOG.md").write_text(log[:first] + entry + log[first:], encoding="utf-8")
        _, changed, notes = run(scratch, write=True)
        page = read(scratch, SRC)
        assert f'<b class="k-u">u{n}</b>' in page and "A <code>new</code> thing is here" in page, "no row for the new slice"
        assert f"u1&ndash;u{n}</b>" in page, "the sidebar range did not move"
        assert f"the {words(n)} that came after it" in page, "the sentence did not move"
        assert "<code>find</code>" in page and "<code>oops</code>" in page, "the command table is missing commands"
        assert f"and {words(n)} updates have followed it" in page, "the section's first sentence did not move"
        assert f"u1` to `u{n}`" in read(scratch, "docs/feats/feats.md")
        assert f"``u1`` to ``u{n}``" in read(scratch, "FEATURE_STATUS.rst")
        d = DRAWER.search(page)
        block = page[slice(*drawer_bounds(page, d.start()))]
        assert int(d.group("n")) == count_rows(block), "the drawer counter is wrong"
        assert f'<b class="k-u">u{n}</b>' in block, "the new row is not in the open drawer"
        _, changed, _ = run(scratch, write=True)
        assert not changed, f"a second run changed {changed}"

        # 2. a new release
        nxt = int(st["latest"]["tag"][1:]) + 1
        data = json.loads(read(scratch, "releases.json"))
        data["releases"].append({
            "tag": f"r{nxt}", "version": f"0.{nxt}.0", "date": "2030-02-03", "channel": "stable",
            "state_schema": 1, "summary": f"r{nxt - 1} plus the updates u1 to u{n}: a test.",
            "url": f"https://example.invalid/releases/tag/r{nxt}", "tarball": "", "sha256": "",
        })
        (scratch / "releases.json").write_text(json.dumps(data), encoding="utf-8")
        _, changed, notes = run(scratch, write=True)
        page = read(scratch, SRC)
        readme = read(scratch, "README.md")
        assert f"Status: **Slice r{nxt}** (version 0.{nxt}.0, released 2030-02-03; the release notes are in [`docs/releases/r{nxt}.md`]" in readme, "the README status did not move"
        assert f"`r{nxt - 1}` is in [`docs/releases/r{nxt - 1}.md`]" in readme, "the README does not point at the previous release"
        assert f"<p>Release r{nxt}</p>" in page and f"Emrac is at release r{nxt}." in page
        assert f"<span>r{nxt} <small>released 2030-02-03</small></span>" in page, "the drawer did not close"
        assert f"After r{nxt} <small>toward r{nxt + 1}, in progress</small></span><em>0</em>" in page, "no new drawer"
        assert f'<a href="https://example.invalid/releases/tag/r{nxt}">r{nxt}</a>' in page, "no release row or entry"
        assert f"r{nxt - 1} plus u1&ndash;u{n}" in page, "the sidebar lacks the new release"
        assert "that came after it" not in page.split("Where it stands")[1][:400], "the sentence still counts slices"
        _, changed, _ = run(scratch, write=True)
        assert not changed, f"a second run after the release changed {changed}"

        # 3. the first slice of the next cycle
        log = read(scratch, "CHANGELOG.md")
        entry = f"## Slice u1 (after r{nxt}) {DASH} 2030-02-04 {DASH} First of the next cycle\n\nBody.\n\n"
        first = log.index("## Slice u")
        (scratch / "CHANGELOG.md").write_text(log[:first] + entry + log[first:], encoding="utf-8")
        _, changed, _ = run(scratch, write=True)
        page = read(scratch, SRC)
        assert f'<b class="k-u">u1</b> <small>since r{nxt}</small>' in page and f"updates since r{nxt}" in page
        assert "the one that came after it" in page or "the one that came" in page, "the sentence did not come back"
        _, changed, _ = run(scratch, write=True)
        assert not changed, f"a second run in the new cycle changed {changed}"
    print("site-sync self-test ok: a new slice, a new release, and the first slice after it")


def main(argv):
    root = Path(__file__).resolve().parent.parent
    if "--root" in argv:
        root = Path(argv[argv.index("--root") + 1]).resolve()
    if "--self-test" in argv:
        self_test(root)
        return 0
    st, changed, notes = run(root, write="--check" not in argv)
    if not changed:
        print("site-sync: everything is in step")
        return 0
    verb = "would change" if "--check" in argv else "changed"
    print("site-sync " + verb + ": " + ", ".join(changed))
    for n in notes:
        print("  - " + n)
    return 1 if "--check" in argv else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
