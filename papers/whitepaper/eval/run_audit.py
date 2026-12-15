#!/usr/bin/env python3
"""E2 and E3: run `emrac audit` over the reconstructed attack samples and over real PKGBUILDs.

  run_audit.py attacks --binary BIN --label LABEL     E2: the samples in samples/attacks, against expected.tsv
  run_audit.py real    --binary BIN --label LABEL     E3: every PKGBUILD in a directory (default: eval/real)

Results go to results/LABEL/: the raw findings (JSON) and a table (TSV). Nothing in a sample is ever
run: `emrac audit` only reads. The audit is given a private, empty HOME.
"""
import argparse, json, os, shutil, subprocess, sys, tarfile, tempfile, time
from pathlib import Path

HERE = Path(__file__).resolve().parent
RANK = {"none": -1, "info": 0, "warning": 1, "high": 2, "critical": 3}


def materialise(src: Path, dst: Path) -> None:
    """Copies a sample and makes the files that are not stored in the repository: an executable and an
    archive, so that no compiled program is ever committed."""
    shutil.copytree(src, dst)
    for ph in list(dst.glob("*.placeholder")):
        name = ph.name[: -len(".placeholder")]
        if ph.read_text().startswith("@ELF@"):
            shutil.copy("/usr/bin/true", dst / name)  # a real, harmless ELF file
        elif ph.read_text().startswith("@TGZ@"):
            with tarfile.open(dst / name, "w:gz") as t:
                inner = dst / "note.txt"
                inner.write_text("not a payload\n")
                t.add(inner, arcname="note.txt")
            inner.unlink()
        ph.unlink()


def audit(binary: str, target: Path, home: Path):
    t0 = time.perf_counter()
    p = subprocess.run([binary, "audit", "--json", "--offline", str(target)], capture_output=True, text=True,
                       env={"HOME": str(home), "PATH": "/usr/bin", "LC_ALL": "C", "NO_COLOR": "1"}, timeout=120)
    dt = time.perf_counter() - t0
    try:
        data = json.loads(p.stdout) if p.stdout.strip() else []
    except json.JSONDecodeError:
        data = []
    findings = [dict(f, target=d.get("target")) for d in data for f in d.get("findings", [])]
    return findings, p.returncode, dt


def max_sev(findings):
    return max((f["severity"] for f in findings), key=lambda s: RANK.get(s, -1), default="none")


def attacks(a):
    expected = {}
    for line in (HERE / "expected.tsv").read_text().splitlines()[1:]:
        c = line.split("\t")
        expected[c[0]] = dict(technique=c[1], name=c[2], rules=[r for r in c[3].split(",") if r], sev=c[4], note=c[5] if len(c) > 5 else "")
    out, rows = {}, []
    with tempfile.TemporaryDirectory() as tmp:
        home = Path(tmp) / "home"
        home.mkdir()
        for d in sorted((HERE / "samples" / "attacks").iterdir()):
            sid = d.name.split("-")[0]
            work = Path(tmp) / d.name
            materialise(d, work)
            findings, rc, dt = audit(a.binary, work, home)
            e = expected[sid]
            fired = sorted({f["rule"] for f in findings})
            got = max_sev(findings)
            rules_ok = all(r in fired for r in e["rules"])
            sev_ok = RANK.get(got, -1) >= RANK[e["sev"]]
            if sid.startswith("B"):  # the control: nothing above info is expected
                hit = RANK.get(got, -1) <= RANK["info"]
            elif sid.startswith("L"):  # a documented limit: shown, not scored
                hit = None
            else:
                hit = rules_ok and sev_ok
            detected = None if sid.startswith("L") else ((RANK.get(got, -1) >= RANK[e["sev"]]) if not sid.startswith("B") else hit)
            out[sid] = dict(name=e["name"], technique=e["technique"], expected=e["rules"], expected_min_severity=e["sev"],
                            fired=fired, max_severity=got, exit_status=rc, seconds=round(dt, 4), match=hit, detected=detected,
                            added_after_first_run="added after the first run" in e["note"],
                            findings=[{k: f[k] for k in ("rule", "severity", "file", "line")} for f in findings])
            rows.append((sid, e["name"], ",".join(e["rules"]) or "-", e["sev"], ",".join(fired) or "-", got, "limit" if hit is None else ("yes" if hit else "NO"), "limit" if detected is None else ("yes" if detected else "NO")))
    res = HERE / "results" / a.label
    res.mkdir(parents=True, exist_ok=True)
    (res / "attacks.json").write_text(json.dumps(out, indent=2) + "\n")
    with open(res / "attacks.tsv", "w") as f:
        f.write("id\tname\texpected_rules\texpected_min_severity\tfired_rules\tmax_severity\trule_match\tdetected_at_severity\n")
        for r in rows:
            f.write("\t".join(r) + "\n")
    scored = [r for r in rows if r[6] != "limit"]
    hits = sum(1 for r in scored if r[6] == "yes")
    caught = sum(1 for r in scored if r[7] == "yes")
    print(f"{a.label}: {hits} of {len(scored)} fire the expected rule; {caught} of {len(scored)} are caught at the expected severity (unscored limits: {len(rows)-len(scored)})")
    for r in rows:
        if r[6] == "limit":
            print(f"  limit {r[0]} {r[1]}: fired {r[4]} (max {r[5]})")
        elif r[6] != "yes":
            print(f"  rule NO  {r[0]} {r[1]}: expected {r[2]} at least {r[3]}, got {r[4]} ({r[5]})  detected-at-severity: {r[7]}")


def real(a):
    root = Path(a.dir)
    files = sorted(root.glob("*/PKGBUILD"))
    out, rows = {}, []
    with tempfile.TemporaryDirectory() as tmp:
        home = Path(tmp)
        for f in files:
            findings, rc, dt = audit(a.binary, f.parent, home)
            name = f.parent.name
            out[name] = dict(max_severity=max_sev(findings), exit_status=rc, seconds=round(dt, 4),
                             findings=[{k: x[k] for k in ("rule", "severity", "file", "line")} for x in findings])
            rows.append((name, max_sev(findings), ",".join(sorted({x["rule"] for x in findings})) or "-"))
    res = HERE / "results" / a.label
    res.mkdir(parents=True, exist_ok=True)
    (res / "real.json").write_text(json.dumps(out, indent=2) + "\n")
    with open(res / "real.tsv", "w") as fh:
        fh.write("package\tmax_severity\trules\n")
        for r in rows:
            fh.write("\t".join(r) + "\n")
    from collections import Counter
    c = Counter(r[1] for r in rows)
    print(f"{a.label}: {len(rows)} real recipes; worst severity: " + ", ".join(f"{k}={v}" for k, v in sorted(c.items())))


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("what", choices=["attacks", "real"])
    ap.add_argument("--binary", required=True)
    ap.add_argument("--label", required=True)
    ap.add_argument("--dir", default=str(HERE / "real"))
    a = ap.parse_args()
    (attacks if a.what == "attacks" else real)(a)
