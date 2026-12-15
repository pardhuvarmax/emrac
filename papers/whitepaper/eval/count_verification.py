#!/usr/bin/env python3
"""E1: what the verification consists of, counted from the repository at the reference commit.

  count_verification.py --label LABEL
Counts tests from `cargo test --workspace -- --list`, end-to-end scripts and their checks from dev/e2e,
and the fault-injection points from the sources. Nothing here asserts that the tests pass: that is what
`dev/ci.sh` establishes; this says how much there is to pass.
"""
import argparse, collections, json, re, subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
HERE = Path(__file__).resolve().parent


def tests():
    # cargo prints "Running ... (target/debug/deps/NAME-hash)" on stderr and the test names on stdout
    # of the same process; read them as one stream in the order cargo produced them
    p = subprocess.run(["/usr/bin/cargo", "test", "--workspace", "--locked", "--", "--list"], cwd=ROOT, stdout=subprocess.PIPE,
                       stderr=subprocess.STDOUT, text=True, env={"PATH": "/usr/bin:/usr/sbin:/bin", "HOME": str(Path.home())})
    suites, cur = collections.OrderedDict(), None
    for line in p.stdout.splitlines():
        m = re.search(r"Running .*\((?:.*/)?([A-Za-z0-9_]+)-[0-9a-f]+\)", line)
        if m:
            cur = m.group(1)
            suites.setdefault(cur, [])
        elif line.endswith(": test") and cur is not None:
            suites[cur].append(line[: -len(": test")])
    names = {"emrac_core": "unit tests of the core library", "emrac": "unit tests of the command-line binary",
             "cli": "integration tests of the command line"}
    by_suite = {names.get(k, k): len(v) for k, v in suites.items() if v}
    modules = collections.Counter(t.split("::")[0] for t in suites.get("emrac_core", []))
    return by_suite, modules


def e2e():
    scripts, checks = {}, 0
    for f in sorted((ROOT / "dev" / "e2e").glob("*.sh")):
        n = len(re.findall(r"^ck ", f.read_text(), re.M))
        if n:
            scripts[f.name] = n
            checks += n
    return scripts, checks


def faults():
    names = set()
    for f in (ROOT / "crates").rglob("*.rs"):
        names.update(re.findall(r'fault::point\("([^"]+)"', f.read_text(errors="ignore")))
    return sorted(names)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--label", required=True)
    a = ap.parse_args()
    by_suite, modules = tests()
    scripts, checks = e2e()
    fp = faults()
    commit = subprocess.run(["git", "rev-parse", "--short", "HEAD"], cwd=ROOT, capture_output=True, text=True).stdout.strip()
    dirty = bool(subprocess.run(["git", "status", "--porcelain", "--untracked-files=no"], cwd=ROOT, capture_output=True, text=True).stdout.strip())
    loc = {}
    for crate in ("emrac-core", "emrac-cli"):
        n = sum(len(p.read_text(errors="ignore").splitlines()) for p in (ROOT / "crates" / crate / "src").rglob("*.rs"))
        loc[crate] = n
    res = dict(commit=commit, tree_modified=dirty, test_suites=by_suite, tests_total=sum(by_suite.values()),
               core_modules_with_most_tests=modules.most_common(8), e2e_scripts=len(scripts), e2e_checks=checks,
               e2e_checks_by_script=scripts, fault_points=fp, lines_of_rust=loc)
    d = HERE / "results" / a.label
    d.mkdir(parents=True, exist_ok=True)
    (d / "verification.json").write_text(json.dumps(res, indent=2) + "\n")
    print(f"commit {commit}{' (tree modified)' if dirty else ''}: {res['tests_total']} tests in {len(by_suite)} suites; "
          f"{len(scripts)} end-to-end scripts with {checks} checks; {len(fp)} fault points; Rust lines {loc}")
    for k, v in by_suite.items():
        print(f"  {v:5d}  {k}")


main()
