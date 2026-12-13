#!/usr/bin/env python3
"""Reports new upstream releases of the projects whose config emrac tracks, quoting the lines of
their release notes that talk about breaking, removed, renamed or deprecated things.

It writes a report for a person; it never writes a rule. A rule goes into
crates/emrac-core/src/confevolve_rules.toml after someone has read the project's own notes.

  dev/upstream-watch.py               print the report (exit 0; the report is empty when nothing is new)
  dev/upstream-watch.py --update-state   also move `last` in dev/upstream-watch.json to the newest tag read
  dev/upstream-watch.py --self-test      check the extraction against fixed text (no network)

GITHUB_TOKEN, if set, is used for the API (a higher rate limit).
"""
import json
import os
import re
import sys
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
STATE = os.path.join(HERE, "upstream-watch.json")
WORDS = re.compile(r"\b(break\w*|remov\w*|renam\w*|deprecat\w*|replac\w*|overhaul\w*|no longer|drop\w*|migrat\w*)\b", re.I)


def interesting(body):
    """Lines of a release body that mention a change in what users have to do, with the heading
    they sit under. Verbatim; nothing is interpreted."""
    out, heading = [], ""
    for raw in (body or "").splitlines():
        line = raw.strip()
        if not line:
            continue
        if line.startswith("#"):
            heading = line.lstrip("# ").strip()
            continue
        if WORDS.search(line) or WORDS.search(heading):
            out.append((heading, line))
    return out


def newer_than(releases, last):
    """Releases published after tag `last`, newest first. All of them when `last` is unknown."""
    tags = [r["tag_name"] for r in releases]
    if last in tags:
        return releases[: tags.index(last)]
    return releases


def fetch(repo):
    req = urllib.request.Request(
        f"https://api.github.com/repos/{repo}/releases?per_page=30",
        headers={"Accept": "application/vnd.github+json", "User-Agent": "emrac-upstream-watch"},
    )
    if os.environ.get("GITHUB_TOKEN"):
        req.add_header("Authorization", "Bearer " + os.environ["GITHUB_TOKEN"])
    with urllib.request.urlopen(req, timeout=30) as r:
        return [x for x in json.load(r) if not x.get("draft") and not x.get("prerelease")]


def report(state, get=fetch):
    parts, newest = [], {}
    for p in state["projects"]:
        try:
            releases = get(p["repo"])
        except Exception as e:  # a failed fetch is said, not hidden
            parts.append(f"## {p['name']}\n\nCould not read the releases: {e}\n")
            continue
        new = newer_than(releases, p.get("last"))
        if releases:
            newest[p["name"]] = releases[0]["tag_name"]
        chunks = []
        for r in reversed(new):
            found = interesting(r.get("body"))
            if found:
                lines = "\n".join(f"- {line}" if not h else f"- ({h}) {line}" for h, line in found)
                chunks.append(f"### {r['tag_name']}\n{r['html_url']}\n\n{lines}\n")
        if chunks:
            parts.append(f"## {p['name']} (package `{p['package']}`, last read: {p.get('last') or 'none'})\n\n" + "\n".join(chunks))
    return "\n".join(parts), newest


def self_test():
    body = "## Breaking Changes\n- Windowrule syntax has been completely overhauled.\n- `a` replaces `b`\n\n## Fixes\n- fix a crash\n- removed a leak in the renderer\n"
    got = interesting(body)
    assert ("Breaking Changes", "- Windowrule syntax has been completely overhauled.") in got, got
    assert any("replaces" in l for _, l in got), got
    assert any("removed a leak" in l for _, l in got), got  # a keyword match: a person reads it
    assert not any("fix a crash" in l for _, l in got), got
    rel = [{"tag_name": t} for t in ("v3", "v2", "v1")]
    assert [r["tag_name"] for r in newer_than(rel, "v2")] == ["v3"]
    assert [r["tag_name"] for r in newer_than(rel, "v3")] == []
    assert len(newer_than(rel, None)) == 3 and len(newer_than(rel, "zzz")) == 3
    fake = lambda repo: [
        {"tag_name": "v2", "html_url": "https://x/v2", "body": "## Breaking\n- `old` removed"},
        {"tag_name": "v1", "html_url": "https://x/v1", "body": "- `older` removed"},
    ]
    text, newest = report({"projects": [{"name": "P", "repo": "o/p", "package": "p", "last": "v1"}]}, fake)
    assert "`old` removed" in text and "older" not in text and newest == {"P": "v2"}, text
    text, _ = report({"projects": [{"name": "P", "repo": "o/p", "package": "p", "last": "v2"}]}, fake)
    assert text == "", text
    boom = lambda repo: (_ for _ in ()).throw(OSError("offline"))
    text, _ = report({"projects": [{"name": "P", "repo": "o/p", "package": "p", "last": None}]}, boom)
    assert "Could not read" in text, text
    print("upstream-watch self-test ok")


def main(argv):
    if "--self-test" in argv:
        return self_test()
    with open(STATE) as f:
        state = json.load(f)
    text, newest = report(state)
    if text.strip():
        print("# New upstream notes to read for emrac's migration rules\n")
        print(text)
    if "--update-state" in argv:
        for p in state["projects"]:
            p["last"] = newest.get(p["name"], p.get("last"))
        with open(STATE, "w") as f:
            json.dump(state, f, indent=2)
            f.write("\n")


if __name__ == "__main__":
    main(sys.argv[1:])
