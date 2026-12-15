#!/usr/bin/env python3
"""E5: what Emrac costs to run. Offline, read-only commands, a throwaway HOME, each repeated; wall-clock
time from a monotonic clock and peak memory from the kernel's accounting of the child (ru_maxrss).

  run_perf.py --binary BIN --label LABEL [--runs 20]
"""
import argparse, json, os, platform, statistics, subprocess, tempfile, time
from pathlib import Path

HERE = Path(__file__).resolve().parent


def run_once(argv, env):
    t0 = time.perf_counter()
    p = subprocess.Popen(argv, env=env, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    _, status, ru = os.wait4(p.pid, 0)
    return time.perf_counter() - t0, ru.ru_maxrss / 1024.0  # seconds, MiB


def pct(xs, q):
    xs = sorted(xs)
    return xs[min(len(xs) - 1, int(round(q * (len(xs) - 1))))]


def machine():
    cpu = next((l.split(":", 1)[1].strip() for l in open("/proc/cpuinfo") if l.startswith("model name")), "?")
    mem = next((int(l.split()[1]) for l in open("/proc/meminfo") if l.startswith("MemTotal")), 0)
    return dict(cpu=cpu, logical_cpus=os.cpu_count(), ram_gib=round(mem / 1048576, 1), kernel=platform.release())


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--binary", required=True)
    ap.add_argument("--label", required=True)
    ap.add_argument("--runs", type=int, default=20)
    a = ap.parse_args()
    audit_target = str(HERE / "samples" / "attacks" / "A01-remote-exec")
    clean_target = str(HERE / "samples" / "attacks" / "B01-control-clean")
    cases = [
        ("version", [a.binary, "--version"]),
        ("search (official, offline)", [a.binary, "search", "--offline", "ripgrep"]),
        ("info (official, offline)", [a.binary, "info", "--offline", "ripgrep"]),
        ("install plan (dry run, offline)", [a.binary, "install", "--dry-run", "--offline", "ripgrep"]),
        ("audit of a small recipe", [a.binary, "audit", "--offline", clean_target]),
        ("audit of a risky recipe", [a.binary, "audit", "--offline", audit_target]),
        ("doctor (offline)", [a.binary, "doctor"]),
    ]
    out = {"machine": machine(), "runs": a.runs, "cases": {}}
    with tempfile.TemporaryDirectory() as home:
        env = {"HOME": home, "PATH": "/usr/bin:/usr/sbin:/bin", "LC_ALL": "C", "NO_COLOR": "1"}
        for name, argv in cases:
            run_once(argv, env)  # one warm-up, not counted: the page cache is the same for every case
            times, mems = [], []
            for _ in range(a.runs):
                t, m = run_once(argv, env)
                times.append(t); mems.append(m)
            out["cases"][name] = dict(median_s=round(statistics.median(times), 4), p95_s=round(pct(times, 0.95), 4),
                                      min_s=round(min(times), 4), peak_mib_median=round(statistics.median(mems), 1),
                                      peak_mib_max=round(max(mems), 1))
            c = out["cases"][name]
            print(f"  {name:<34} median {c['median_s']*1000:8.1f} ms   p95 {c['p95_s']*1000:8.1f} ms   peak {c['peak_mib_median']:6.1f} MiB")
    # audit time over every real recipe, from E3
    real = HERE / "results" / a.label / "real.json"
    if real.exists():
        secs = [v["seconds"] for v in json.loads(real.read_text()).values()]
        out["audit_over_real_recipes"] = dict(recipes=len(secs), median_s=round(statistics.median(secs), 4),
                                              p95_s=round(pct(secs, 0.95), 4), max_s=round(max(secs), 4))
        print(f"  audit over {len(secs)} real recipes: median {statistics.median(secs)*1000:.1f} ms, max {max(secs)*1000:.1f} ms")
    res = HERE / "results" / a.label
    res.mkdir(parents=True, exist_ok=True)
    (res / "perf.json").write_text(json.dumps(out, indent=2) + "\n")


if __name__ == "__main__":
    main()
