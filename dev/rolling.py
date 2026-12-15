#!/usr/bin/env python3
"""Rolling builds: every update (u) that lands on main becomes a signed build you can follow, with no
tag. Releases (r) stay the stable cycle releases.

A build is made when the changelog has a newer `## Slice uN (after rK)` than the rolling builds
already in `releases.json` (K is the newest stable release). It is the source of main at that commit,
as a tarball whose version says `0.<K>.<N>` (so `emrac self upgrade` sees it as newer than rK and
older than the next release), kept on the project page under `rolling/`; the newest 10 are kept.
`releases.json` lists them with channel `rolling`; `emrac config set self.channel rolling` follows
them. The index is signed afterwards (`dev/release.sh sign`), and `rolling.html` shows the archive.

  dev/rolling.py plan [--sha SHA]        print the build that is due (tag version title), or nothing
  dev/rolling.py build --sha SHA         make it: tarball, index entry, pruning, the page
  dev/rolling.py page [--check]          write rolling.html from the index (--check: exit 1 if stale)
  dev/rolling.py --self-test

See docs/plan/r4/u4-rolling-builds.md.
"""
import gzip
import hashlib
import html
import io
import json
import re
import subprocess
import sys
import tarfile
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SITE = "https://pardhuvarmax.github.io/emrac"
KEEP = 10
DASH = "—"
SLICE = re.compile(r"^## Slice u(\d+) \(after (r\d+)\) " + DASH + r" (\d{4}-\d{2}-\d{2}) " + DASH + r" (.+)$", re.M)
# what a build leaves out: pictures and research (the source builds and its tests pass without them),
# and the builds themselves
# docs, the changelog and the site are not needed to compile or to pass the tests (checked: all of
# them pass without), and every build stays in git's history for good, so a build is kept small
EXCLUDE_DIRS = ("assets/", "research/", "rolling/", "docs/", "paper/", "papers/")
EXCLUDE_FILES = ("CHANGELOG.md", "FEATURE_STATUS.rst", "index.html", "rolling.html", "paper.html")
EXCLUDE_PREFIXES = ("releases.json", "migrations.toml")
EXCLUDE_EXT = (".png", ".gif", ".mp4", ".webm", ".jpg", ".jpeg")


def stable_latest(index):
    stable = [r for r in index["releases"] if r.get("channel") == "stable" and re.fullmatch(r"r\d+", r["tag"])]
    return max(stable, key=lambda r: int(r["tag"][1:]))


def rolling_numbers(index, cycle):
    out = []
    for r in index["releases"]:
        m = re.fullmatch(re.escape(cycle) + r"-u(\d+)", r["tag"])
        if r.get("channel") == "rolling" and m:
            out.append(int(m.group(1)))
    return out


def plan(index, changelog):
    """The build that is due: None, or a dict with tag, version, n, cycle, title, date."""
    base = stable_latest(index)
    cycle = base["tag"]
    slices = [(int(m.group(1)), m.group(3), m.group(4)) for m in SLICE.finditer(changelog) if m.group(2) == cycle]
    if not slices:
        return None
    n, date, title = max(slices)
    if n <= max(rolling_numbers(index, cycle), default=0):
        return None
    major, minor, _ = base["version"].split(".")
    return {"tag": f"{cycle}-u{n}", "version": f"{major}.{minor}.{n}", "n": n, "cycle": cycle,
            "title": title, "base_version": base["version"]}


def bump(cargo_toml, cargo_lock, cur, new):
    """The workspace version and the two workspace crates in the lock file, as release.sh bumps them."""
    toml, n = re.subn(r'(\[workspace\.package\][^\[]*?\nversion = ")' + re.escape(cur) + '"', r"\g<1>" + new + '"', cargo_toml, count=1)
    if n != 1:
        raise SystemExit("could not find the workspace version in Cargo.toml")
    lock = cargo_lock
    for name in ("emrac-cli", "emrac-core"):
        lock, n = re.subn(r'(name = "%s"\nversion = ")%s"' % (name, re.escape(cur)), r"\g<1>" + new + '"', lock, count=1)
        if n != 1:
            raise SystemExit("could not find %s in Cargo.lock" % name)
    return toml, lock


def kept(rel):
    return (not (rel + "/").startswith(EXCLUDE_DIRS)
            and rel not in EXCLUDE_FILES
            and not rel.startswith(EXCLUDE_PREFIXES)
            and not rel.lower().endswith(EXCLUDE_EXT))


def make_tarball(git_tar, tag, cur, new, mtime):
    """`git archive` output (any prefix) as a tar.gz that unpacks to emrac-<tag>/, with the version
    bumped, the leftovers left out, and everything fixed (order, owner, times) so the same commit
    always gives the same bytes. Returns (bytes, sha256)."""
    src = tarfile.open(fileobj=io.BytesIO(git_tar), mode="r:")
    members = {}
    for m in src.getmembers():
        parts = m.name.split("/", 1)
        rel = parts[1] if len(parts) == 2 else ""
        if m.name == "pax_global_header" or not rel or not kept(rel):
            continue
        members[rel] = m
    data = {rel: src.extractfile(m).read() for rel, m in members.items() if m.isfile()}
    toml, lock = bump(data["Cargo.toml"].decode(), data["Cargo.lock"].decode(), cur, new)
    data["Cargo.toml"], data["Cargo.lock"] = toml.encode(), lock.encode()
    raw = io.BytesIO()
    with gzip.GzipFile(fileobj=raw, mode="wb", mtime=0, compresslevel=9) as gz:
        with tarfile.open(fileobj=gz, mode="w", format=tarfile.GNU_FORMAT) as out:
            top = tarfile.TarInfo(f"emrac-{tag}")
            top.type, top.mode, top.mtime = tarfile.DIRTYPE, 0o755, mtime
            out.addfile(top)
            for rel in sorted(members):
                m = members[rel]
                ti = tarfile.TarInfo(f"emrac-{tag}/{rel}")
                ti.mtime, ti.uid, ti.gid, ti.uname, ti.gname = mtime, 0, 0, "", ""
                if m.isdir():
                    ti.type, ti.mode = tarfile.DIRTYPE, 0o755
                    out.addfile(ti)
                elif m.issym():
                    ti.type, ti.linkname, ti.mode = tarfile.SYMTYPE, m.linkname, 0o777
                    out.addfile(ti)
                elif m.isfile():
                    ti.size, ti.mode = len(data[rel]), 0o755 if m.mode & 0o111 else 0o644
                    out.addfile(ti, io.BytesIO(data[rel]))
    blob = raw.getvalue()
    return blob, hashlib.sha256(blob).hexdigest()


def add_entry(index, entry):
    """Adds a rolling build and drops the oldest beyond KEEP. Returns the tags that were dropped."""
    index["releases"] = [r for r in index["releases"] if r["tag"] != entry["tag"]] + [entry]
    rolling = sorted((r for r in index["releases"] if r.get("channel") == "rolling"),
                     key=lambda r: tuple(int(x) for x in r["version"].split(".")))
    dropped = [r["tag"] for r in rolling[:-KEEP]]
    index["releases"] = [r for r in index["releases"] if r["tag"] not in dropped]
    return dropped


def entry_for(p, sha256, date, state_schema):
    summary = re.sub(r"[`\x00-\x1f]", "", p["title"]).strip()[:300]
    return {"tag": p["tag"], "version": p["version"], "date": date, "channel": "rolling",
            "state_schema": state_schema, "summary": summary, "url": f"{SITE}/rolling.html#{p['tag']}",
            "tarball": f"{SITE}/rolling/emrac-{p['tag']}.tar.gz", "sha256": sha256}


PAGE = """<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Emrac rolling builds</title>
<style>
:root{{color-scheme:dark;--bg:#101317;--box:#171b21;--box2:#1c2128;--line:#2a313a;--head:#e8ebf0;--text:#c6ccd4;--muted:#8a929d;--link:#1793D1;--linkh:#52b6ec;--ok:#3DDC84;
--sans:Verdana,"DejaVu Sans",Tahoma,"Segoe UI",system-ui,sans-serif;--mono:"DejaVu Sans Mono","Liberation Mono",Menlo,Consolas,monospace}}
@media (prefers-color-scheme:light){{:root{{color-scheme:light;--bg:#f3f6f9;--box:#fff;--box2:#eef2f6;--line:#d5dce4;--head:#11161c;--text:#2a323b;--muted:#5d6672;--link:#0b6fa8;--linkh:#084f78;--ok:#16813e}}}}
body{{margin:0;background:var(--bg);color:var(--text);font:14px/1.65 var(--sans)}}
a{{color:var(--link);text-decoration:none}}a:hover{{color:var(--linkh);text-decoration:underline}}
main{{max-width:1100px;margin:0 auto;padding:28px clamp(16px,3vw,40px) 64px}}
h1{{color:var(--head);font-size:26px;margin:.2em 0 .1em}}h2{{color:var(--head);font-size:17px;margin:1.6em 0 .4em}}
code,pre,.mono{{font-family:var(--mono)}}code{{background:var(--box2);border:1px solid var(--line);padding:1px 5px;font-size:12.5px;color:var(--head)}}
pre{{background:var(--box);border:1px solid var(--line);padding:12px 14px;overflow:auto}}
table{{width:100%;border-collapse:collapse;background:var(--box);border:1px solid var(--line)}}
th,td{{text-align:left;padding:9px 12px;border-bottom:1px solid var(--line);vertical-align:top}}th{{color:var(--muted);font-weight:600;font-size:12.5px}}
tr.latest{{background:var(--box2);box-shadow:inset 3px 0 0 var(--ok)}}tr.latest td:first-child b{{color:var(--ok)}}
.tag{{display:inline-block;margin-left:8px;padding:0 7px;border:1px solid var(--ok);color:var(--ok);font-size:11.5px}}
.muted{{color:var(--muted)}}small{{color:var(--muted)}}
</style>
</head>
<body>
<main>
<p><a href="./">&larr; Emrac</a></p>
<h1>Rolling builds</h1>
<p class="muted">Every update (<b>u</b>) that lands on main becomes a signed build you can follow, without waiting for the next release. Releases (<b>r</b>) stay the stable cycle releases.</p>

<h2>What the signature means</h2>
<p>A rolling build is signed by the release key when it comes out of this project's pipeline: a push to <code>main</code> added an update and CI passed. <b>No person reviews or approves it</b>, which a release (<b>r</b>) always gets. So the signature says &ldquo;this came from the project's repository and pipeline&rdquo;, not &ldquo;someone looked at it&rdquo;. Whatever lands on <code>main</code> and passes CI is signed, so use <code>rolling</code> only if you accept that; the default channel, <code>stable</code>, gets releases only.</p>

<h2>Follow them</h2>
<pre>emrac config set self.channel rolling
emrac self sync
emrac self upgrade</pre>
<p>The default channel, <code>stable</code>, ignores these builds. Go back with <code>emrac config set self.channel stable</code>. Each build is built from source on your machine by <code>emrac self upgrade</code>, after its SHA-256 is checked against the signed index (<a href="releases.json">releases.json</a>, <a href="releases.json.asc">releases.json.asc</a>). A build is the source of main at that update, without pictures, documentation and research notes (about 0.9&nbsp;MiB); its version is <code>0.&lt;cycle&gt;.&lt;update&gt;</code>, newer than the release it follows and older than the next one.</p>

<h2>The newest {count} builds</h2>
{table}
<p><small>Older builds are removed from this page and from the index; the stable releases are listed on the <a href="./#releases">project page</a>.</small></p>
</main>
</body>
</html>
"""


def render_page(index):
    rolling = sorted((r for r in index["releases"] if r.get("channel") == "rolling"),
                     key=lambda r: tuple(int(x) for x in r["version"].split(".")), reverse=True)
    if not rolling:
        table = '<p class="muted">No rolling build has been made yet.</p>'
    else:
        rows = []
        for i, r in enumerate(rolling):
            mark = '<span class="tag">latest</span>' if i == 0 else ""
            rows.append(
                f'<tr id="{html.escape(r["tag"])}"{" class=latest" if i == 0 else ""}>'
                f'<td><b>{html.escape(r["tag"])}</b>{mark}<br><small>{html.escape(r["version"])}</small></td>'
                f'<td>{html.escape(r["date"])}</td><td>{html.escape(r["summary"])}</td>'
                f'<td><a href="{html.escape(r["tarball"])}">tar.gz</a><br><small class="mono">{html.escape(r["sha256"][:16])}&hellip;</small></td></tr>'
            )
        table = ("<table><thead><tr><th>Build</th><th>Date</th><th>What changed</th><th>Archive</th></tr></thead><tbody>\n"
                 + "\n".join(rows) + "\n</tbody></table>")
    return PAGE.format(count=len(rolling), table=table)


def run(cmd, **kw):
    return subprocess.run(cmd, check=True, capture_output=True, **kw).stdout


def load_index():
    return json.loads((ROOT / "releases.json").read_text(encoding="utf-8"))


def save_index(index):
    (ROOT / "releases.json").write_text(json.dumps(index, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def cmd_plan(sha):
    changelog = run(["git", "show", f"{sha}:CHANGELOG.md"], cwd=ROOT).decode() if sha else (ROOT / "CHANGELOG.md").read_text(encoding="utf-8")
    p = plan(load_index(), changelog)
    if p:
        print(f"{p['tag']} {p['version']} {p['title']}")
    return p


def cmd_build(sha):
    changelog = run(["git", "show", f"{sha}:CHANGELOG.md"], cwd=ROOT).decode()
    index = load_index()
    p = plan(index, changelog)
    if not p:
        print("no rolling build is due")
        return
    mtime = int(run(["git", "show", "-s", "--format=%ct", sha], cwd=ROOT).decode().strip())
    date = run(["git", "show", "-s", "--format=%cs", sha], cwd=ROOT).decode().strip()
    git_tar = run(["git", "archive", "--format=tar", f"--prefix=src/", sha], cwd=ROOT)
    blob, digest = make_tarball(git_tar, p["tag"], p["base_version"], p["version"], mtime)
    out = ROOT / "rolling"
    out.mkdir(exist_ok=True)
    (out / f"emrac-{p['tag']}.tar.gz").write_bytes(blob)
    schema = max((r.get("state_schema", 1) for r in index["releases"] if r.get("channel") == "stable"), default=1)
    dropped = add_entry(index, entry_for(p, digest, date, schema))
    for tag in dropped:
        (out / f"emrac-{tag}.tar.gz").unlink(missing_ok=True)
    save_index(index)
    (ROOT / "rolling.html").write_text(render_page(index), encoding="utf-8")
    print(f"built {p['tag']} ({p['version']}), sha256 {digest}, dropped {dropped or 'nothing'}")


def cmd_page(check):
    page = render_page(load_index())
    path = ROOT / "rolling.html"
    old = path.read_text(encoding="utf-8") if path.exists() else ""
    if check:
        if old != page:
            print("rolling.html is not in step with releases.json")
            sys.exit(1)
        return
    path.write_text(page, encoding="utf-8")


def self_test():
    idx = {"schema": 1, "releases": [
        {"tag": "r3", "version": "0.3.0", "channel": "stable"},
        {"tag": "r4", "version": "0.4.0", "channel": "stable", "state_schema": 1},
        {"tag": "r2-aur", "version": "0.2.0", "channel": "stable"}], "news": []}
    log = (f"## Slice u2 (after r4) {DASH} 2026-12-14 {DASH} Second\n\n## Slice u1 (after r4) {DASH} 2026-12-13 {DASH} `First` thing\n\n"
           f"## Slice u40 (after r3) {DASH} 2026-12-13 {DASH} Old cycle\n")
    p = plan(idx, log)
    assert p and p["tag"] == "r4-u2" and p["version"] == "0.4.2" and p["title"] == "Second", p
    assert plan(idx, "# nothing\n") is None
    idx["releases"].append({"tag": "r4-u2", "version": "0.4.2", "channel": "rolling"})
    assert plan(idx, log) is None, "already built"
    log3 = f"## Slice u3 (after r4) {DASH} 2026-12-15 {DASH} Third\n" + log
    assert plan(idx, log3)["version"] == "0.4.3"
    # the version bump
    toml, lock = bump('[workspace.package]\nversion = "0.4.0"\n', 'name = "emrac-cli"\nversion = "0.4.0"\n\nname = "emrac-core"\nversion = "0.4.0"\n', "0.4.0", "0.4.7")
    assert 'version = "0.4.7"' in toml and lock.count('version = "0.4.7"') == 2
    try:
        bump("nothing", lock, "0.4.0", "0.4.7")
        raise AssertionError("a missing version was accepted")
    except SystemExit:
        pass
    # a tarball from a real git repository: deterministic, bumped, trimmed, unpacks to emrac-<tag>/
    with tempfile.TemporaryDirectory() as tmp:
        repo = Path(tmp)
        for rel, body in {"Cargo.toml": '[workspace.package]\nversion = "0.4.0"\n', "Cargo.lock": 'name = "emrac-cli"\nversion = "0.4.0"\n\nname = "emrac-core"\nversion = "0.4.0"\n',
                          "crates/a.rs": "fn main(){}\n", "assets/big.png": "x", "research/n.md": "x", "rolling/old.tar.gz": "x", "docs/p.gif": "x", "docs/ok.md": "ok",
                          "CHANGELOG.md": "x", "paper.html": "x", "paper/emrac.tex": "x", "papers/whitepaper/PLAN.md": "x", "paper/Emrac-Technical-Document.pdf": "x", "index.html": "x", "releases.json": "{}", "releases.json.asc": "x", "migrations.toml": "x", "README.md": "keep", "LICENSE": "keep"}.items():
            (repo / rel).parent.mkdir(parents=True, exist_ok=True)
            (repo / rel).write_text(body)
        (repo / "crates/run.sh").write_text("#!/bin/sh\n")
        (repo / "crates/run.sh").chmod(0o755)
        for c in (["git", "init", "-q"], ["git", "add", "-A"], ["git", "-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "x"]):
            subprocess.run(c, cwd=repo, check=True, capture_output=True)
        g = subprocess.run(["git", "archive", "--format=tar", "--prefix=src/", "HEAD"], cwd=repo, check=True, capture_output=True).stdout
        a, sha_a = make_tarball(g, "r4-u7", "0.4.0", "0.4.7", 1700000000)
        b, sha_b = make_tarball(g, "r4-u7", "0.4.0", "0.4.7", 1700000000)
        assert sha_a == sha_b and a == b, "not deterministic"
        t = tarfile.open(fileobj=io.BytesIO(a), mode="r:gz")
        names = t.getnames()
        assert names[0] == "emrac-r4-u7" and all(n.startswith("emrac-r4-u7") for n in names), names
        assert "emrac-r4-u7/crates/a.rs" in names and "emrac-r4-u7/README.md" in names and "emrac-r4-u7/LICENSE" in names
        assert not any(("assets" in n or "research" in n or "rolling" in n or "docs" in n or "paper" in n or "papers" in n or n.endswith((".png", ".gif", ".pdf"))) for n in names), names
        assert not any(n.endswith(("CHANGELOG.md", "index.html", "paper.html", "releases.json", "releases.json.asc", "migrations.toml")) for n in names), names
        assert b'version = "0.4.7"' in t.extractfile("emrac-r4-u7/Cargo.toml").read()
        assert t.getmember("emrac-r4-u7/crates/run.sh").mode & 0o111 and not t.getmember("emrac-r4-u7/crates/a.rs").mode & 0o111
        assert all(m.uid == 0 and m.mtime == 1700000000 for m in t.getmembers())
    # index entries: added, pruned to KEEP, the others untouched
    idx = {"schema": 1, "releases": [{"tag": "r4", "version": "0.4.0", "channel": "stable", "state_schema": 1}], "news": []}
    for n in range(1, KEEP + 3):
        e = entry_for({"tag": f"r4-u{n}", "version": f"0.4.{n}", "title": f"Slice `{n}`"}, "ab" * 32, "2026-12-14", 1)
        dropped = add_entry(idx, e)
    assert dropped == ["r4-u2"], dropped
    tags = [r["tag"] for r in idx["releases"]]
    assert "r4" in tags and "r4-u1" not in tags and "r4-u2" not in tags and len(tags) == KEEP + 1, tags
    assert idx["releases"][-1]["summary"] == f"Slice {KEEP + 2}" and idx["releases"][-1]["tarball"].endswith("/rolling/emrac-r4-u12.tar.gz")
    # the page: newest first, only it highlighted, escaped
    idx["releases"][-1]["summary"] = "<b>x</b>"
    page = render_page(idx)
    assert page.count("class=latest") == 1 and page.index("r4-u12") < page.index("r4-u11") and "&lt;b&gt;x&lt;/b&gt;" in page
    assert f"The newest {KEEP} builds" in page
    assert "No rolling build" in render_page({"releases": []})
    print("rolling self-test ok")


def main(argv):
    if "--self-test" in argv:
        return self_test()
    if not argv:
        print(__doc__)
        return
    sha = argv[argv.index("--sha") + 1] if "--sha" in argv else None
    if argv[0] == "plan":
        cmd_plan(sha)
    elif argv[0] == "build":
        if not sha:
            raise SystemExit("build needs --sha")
        cmd_build(sha)
    elif argv[0] == "page":
        cmd_page("--check" in argv)
    else:
        raise SystemExit("plan, build or page")


if __name__ == "__main__":
    main(sys.argv[1:])
