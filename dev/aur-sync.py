#!/usr/bin/env python3
"""Writes the values of the newest stable release into the AUR recipe (PKGBUILD):
pkgver, pkgrel=1, _tag and the tarball's sha256, from releases.json. Nothing is pushed to the AUR.

    python3 dev/aur-sync.py [PKGBUILD]           rewrite it (default: ../aur-emrac/PKGBUILD)
    python3 dev/aur-sync.py --check [PKGBUILD]   exit 1 if it is not at the newest release
    python3 dev/aur-sync.py --self-test
`dev/release.sh publish` runs it, so the values need not be copied by hand.
"""
import json
import re
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def latest(root):
    rs = [r for r in json.loads((root / "releases.json").read_text())["releases"]
          if r.get("channel") == "stable" and re.fullmatch(r"r\d+", r["tag"])]
    r = max(rs, key=lambda r: int(r["tag"][1:]))
    if not re.fullmatch(r"[0-9a-f]{64}", r.get("sha256", "")):
        raise SystemExit(f"{r['tag']} has no sha256 in releases.json yet")
    return r


def rewrite(text, r):
    for key, val in (("pkgver", r["version"]), ("pkgrel", "1"), ("_tag", r["tag"])):
        text, n = re.subn(rf"^{key}=.*$", f"{key}={val}", text, count=1, flags=re.M)
        if n != 1:
            raise SystemExit(f"no {key}= line in the PKGBUILD")
    text, n = re.subn(r"^sha256sums=\(.*\)$", f"sha256sums=('{r['sha256']}')", text, count=1, flags=re.M)
    if n != 1:
        raise SystemExit("no one-line sha256sums=(...) in the PKGBUILD")
    return text


def self_test():
    r = {"tag": "r9", "version": "0.9.0", "sha256": "ab" * 32}
    old = "pkgname=emrac\npkgver=0.3.0\npkgrel=4\n_tag=r3\nsource=(x)\nsha256sums=('" + "cd" * 32 + "')\n"
    new = rewrite(old, r)
    assert "pkgver=0.9.0\npkgrel=1\n_tag=r9\n" in new and f"sha256sums=('{'ab' * 32}')" in new and "pkgname=emrac" in new
    assert rewrite(new, r) == new
    for bad in ("pkgver=1\n", old.replace("sha256sums", "x")):
        try:
            rewrite(bad, r)
        except SystemExit:
            continue
        raise AssertionError("an unusable PKGBUILD was accepted")
    print("aur-sync self-test ok")


def main(argv):
    if "--self-test" in argv:
        return self_test()
    paths = [a for a in argv if not a.startswith("--")]
    path = Path(paths[0]) if paths else ROOT.parent / "aur-emrac" / "PKGBUILD"
    if not path.is_file():
        print(f"aur-sync: no PKGBUILD at {path}; nothing written (give its path)")
        return 0
    r = latest(ROOT)
    old = path.read_text()
    new = rewrite(old, r)
    if "--check" in argv:
        if new != old:
            print(f"aur-sync: {path} is not at {r['tag']}")
            sys.exit(1)
        return 0
    if new != old:
        path.write_text(new)
        print(f"aur-sync: {path} is now at {r['tag']} (pkgver={r['version']}, sha256 {r['sha256'][:12]}...)")
    else:
        print(f"aur-sync: {path} already at {r['tag']}")


if __name__ == "__main__":
    main(sys.argv[1:])
