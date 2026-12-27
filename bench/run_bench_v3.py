"""SPLBench-3 harness: SPL vs Rust on four AI-written programs.

Run from the repository root on Linux x86-64 with the compiler built
(cargo build-linux --release):

    python3 bench/run_bench_v3.py --round round3 [--runs 7]

For each task it regenerates the hidden input from a fixed seed (checked
against the task's input.sha256), computes the expected output with the
task's Python oracle, builds the AI-written SPL project and Rust file in a
temporary directory, runs each one once to warm up and then --runs times
(SPL twice: all cores, and SPL_THREADS=1), checks the output against the
oracle, and writes bench/results/ROUND/{env.json,raw.csv,summary.csv,builds.csv}.
Only the Python standard library is used.
"""
import argparse, csv, hashlib, json, os, platform, shutil, statistics, subprocess, sys, tempfile, time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SPL = ROOT / "target" / "x86_64-unknown-linux-gnu" / "release" / "spl"
V3 = ROOT / "bench" / "v3"

# task, generator script, generator args, oracle script, list of (workload name, program args)
TASKS = [
    ("ledger", ROOT / "bench/ledger/gen_input.py", ["24000", "42"], ROOT / "bench/ledger/ledger.py",
     ROOT / "bench/ledger/ledger.sha256", [("ledger N=250", ["250"]), ("ledger N=2000", ["2000"])]),
    ("calc", V3 / "calc/gen.py", ["20000", "3"], V3 / "calc/oracle.py", V3 / "calc/input.sha256", [("calc", [])]),
    ("graph", V3 / "graph/gen.py", ["40000", "50000", "60", "5"], V3 / "graph/oracle.py", V3 / "graph/input.sha256", [("graph", [])]),
    ("life", V3 / "life/gen.py", ["512", "512", "200", "9"], V3 / "life/oracle.py", V3 / "life/input.sha256", [("life 512x512x200", [])]),
]


def sh(cmd, cwd=None):
    return subprocess.run(cmd, cwd=cwd, capture_output=True, text=True, check=True).stdout.strip()


def run_measured(memrun, cmd, cwd, env=None):
    t0 = time.perf_counter()
    p = subprocess.run([memrun] + cmd, cwd=cwd, capture_output=True, env={**os.environ, **(env or {})})
    wall = (time.perf_counter() - t0) * 1000
    if p.returncode != 0:
        raise RuntimeError(f"{cmd} exited {p.returncode}")
    rss, cpu_us = (int(x) for x in p.stderr.decode().split()[-2:])
    return wall, cpu_us / 1000, rss, p.stdout


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--round", required=True)
    ap.add_argument("--runs", type=int, default=7)
    a = ap.parse_args()
    out_dir = ROOT / "bench" / "results" / a.round
    out_dir.mkdir(parents=True, exist_ok=True)
    work = Path(tempfile.mkdtemp(prefix="splbench3-"))
    memrun = str(work / "memrun")
    raw, summary, builds = [], [], []
    try:
        subprocess.run(["rustc", "-O", "--edition", "2024", "-o", memrun, str(ROOT / "bench/memrun.rs")], check=True)
        for task, gen, gargs, oracle, shafile, workloads in TASKS:
            tw = work / task
            tw.mkdir()
            data = subprocess.run([sys.executable, str(gen)] + gargs, capture_output=True, check=True).stdout
            (tw / "input.txt").write_bytes(data)
            digest = hashlib.sha256(data).hexdigest()
            if digest != shafile.read_text().split()[0]:
                sys.exit(f"{task}: input sha256 {digest} does not match {shafile}")
            # build
            sd = tw / "spl"
            shutil.copytree(V3 / task / "ai/spl", sd, ignore=shutil.ignore_patterns("build"))
            (sd / "build").mkdir()
            for step, cmd in (("check", [str(SPL), "--refine", "project", "check"]), ("build", [str(SPL), "--refine", "project", "build"])):
                t0 = time.perf_counter()
                subprocess.run(cmd, cwd=sd, check=True, capture_output=True)
                builds.append({"task": task, "lang": "SPL", "step": step, "ms": round((time.perf_counter() - t0) * 1000, 1)})
            spl_exe = str(next((sd / "build").iterdir()))
            rust_exe = str(tw / "rust")
            t0 = time.perf_counter()
            subprocess.run(["rustc", "-O", "--edition", "2024", "-o", rust_exe, str(V3 / task / "ai/rust/solution.rs")], check=True, capture_output=True)
            builds.append({"task": task, "lang": "Rust", "step": "rustc -O", "ms": round((time.perf_counter() - t0) * 1000, 1)})
            for wname, args in workloads:
                expected = subprocess.run([sys.executable, str(oracle), str(tw / "input.txt")] + args, capture_output=True, check=True).stdout
                variants = [
                    ("SPL", [spl_exe, "--input", "input.txt"] + (["--"] + args if args else []), None),
                    ("SPL 1 core", [spl_exe, "--input", "input.txt"] + (["--"] + args if args else []), {"SPL_THREADS": "1"}),
                    ("Rust", [rust_exe, "input.txt"] + args, None),
                ]
                for lang, cmd, env in variants:
                    run_measured(memrun, cmd, tw, env)
                    samples = []
                    for i in range(a.runs):
                        wall, cpu, rss, out = run_measured(memrun, cmd, tw, env)
                        samples.append((wall, cpu, rss))
                        raw.append({"workload": wname, "lang": lang, "run": i + 1, "wall_ms": round(wall, 2), "cpu_ms": round(cpu, 2), "maxrss_kb": rss})
                    walls = [s[0] for s in samples]
                    row = {"workload": wname, "lang": lang, "median_ms": round(statistics.median(walls), 2),
                           "min_ms": round(min(walls), 2), "max_ms": round(max(walls), 2),
                           "median_cpu_ms": round(statistics.median(s[1] for s in samples), 2),
                           "maxrss_kb": max(s[2] for s in samples), "correct": out == expected}
                    summary.append(row)
                    print(row, flush=True)
        env = {"round": a.round, "date_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
               "git_commit": sh(["git", "rev-parse", "HEAD"], ROOT),
               "spl": sh([str(SPL), "--refine", "--dialect", "spl23", "--version"]), "rustc": sh(["rustc", "-V"]),
               "python": platform.python_version(), "os": platform.platform(),
               "cpu": next((l.split(":", 1)[1].strip() for l in open("/proc/cpuinfo") if l.startswith("model name")), "?"),
               "cores": os.cpu_count(), "runs": a.runs}
        (out_dir / "env.json").write_text(json.dumps(env, indent=2) + "\n")
        for name, rows in (("raw.csv", raw), ("summary.csv", summary), ("builds.csv", builds)):
            with open(out_dir / name, "w", newline="") as fh:
                wr = csv.DictWriter(fh, fieldnames=list(rows[0]))
                wr.writeheader()
                wr.writerows(rows)
        print(f"wrote {out_dir}")
    finally:
        shutil.rmtree(work, ignore_errors=True)


main()
