"""SPL vs Python vs Rust benchmark harness (round-repeatable).

Run from the repository root on Linux x86-64 with the compiler already built
(cargo build-linux --release):

    python3 bench/run_bench.py --round round1 [--runs 7]

It builds every program in a fresh temporary directory, runs each workload
once to warm up and then --runs times, checks that all three languages print
byte-identical output, and writes bench/results/ROUND/{env.json,raw.csv,
summary.csv,builds.csv}. Nothing outside bench/results/ROUND is written.
Only the Python standard library is used.
"""
import argparse, csv, hashlib, json, os, platform, shutil, statistics, subprocess, sys, tempfile, time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
HOST = "x86_64-unknown-linux-gnu"
SPL = ROOT / "target" / HOST / "release" / "spl"


def sh(cmd, cwd=None):
    return subprocess.run(cmd, cwd=cwd, capture_output=True, text=True, check=True).stdout.strip()


MEMRUN = None  # set in main(): bench/memrun.rs, built with rustc


def run_measured(cmd, cwd, env=None):
    """Run cmd under memrun; return (wall_ms, cpu_ms, maxrss_kb, stdout)."""
    t0 = time.perf_counter()
    p = subprocess.run([MEMRUN] + cmd, cwd=cwd, capture_output=True, env={**os.environ, **(env or {})})
    wall = (time.perf_counter() - t0) * 1000
    if p.returncode != 0:
        raise RuntimeError(f"{cmd} exited {p.returncode}")
    rss, cpu_us = (int(x) for x in p.stderr.decode().split()[-2:])
    return wall, cpu_us / 1000, rss, p.stdout


AI_DIR = "bench/ledger/ai_authored"  # set from --ai-dir


def build(work):
    """Build all programs; return {name: argv-prefix} and build timing rows."""
    rows, bins = [], {}

    def step(lang, prog, kind, cmd, cwd):
        t0 = time.perf_counter()
        subprocess.run(cmd, cwd=cwd, check=True, capture_output=True)
        rows.append({"lang": lang, "program": prog, "step": kind, "ms": round((time.perf_counter() - t0) * 1000, 1)})

    for lang, prog, src in (("SPL", "ledger", ROOT / "bench/ledger/spl"),
                            ("SPL tuned", "ledger", ROOT / "bench/ledger/spl_tuned"),
                            ("SPL (AI)", "ledger", ROOT / AI_DIR / "spl"),
                            ("SPL", "raytracer", ROOT / "examples/projects/raytracer23")):
        d = work / f"{lang.replace(' ', '-').replace('(', '').replace(')', '')}-{prog}"
        shutil.copytree(src, d, ignore=shutil.ignore_patterns("build"))
        (d / "build").mkdir()
        step(lang, prog, "check (front end only)", [str(SPL), "--refine", "project", "check"], d)
        step(lang, prog, "build (SPL -> Rust -> native)", [str(SPL), "--refine", "project", "build"], d)
        exe = next((d / "build").iterdir())
        bins[(lang, prog)] = [str(exe)]
    for lang, prog, src in (("Rust", "ledger", ROOT / "bench/ledger/ledger.rs"),
                            ("Rust (AI)", "ledger", ROOT / AI_DIR / "rust/solution.rs"),
                            ("Rust", "raytracer", ROOT / "benchmarks/raytracer/rt.rs")):
        exe = work / f"rust-{prog}-{len(bins)}"
        step(lang, prog, "rustc -O", ["rustc", "-O", "--edition", "2024", "-o", str(exe), str(src)], work)
        bins[(lang, prog)] = [str(exe)]
    for lang, prog, src in (("Python", "ledger", ROOT / "bench/ledger/ledger.py"),
                            ("Python (AI)", "ledger", ROOT / AI_DIR / "python/solution.py"),
                            ("Python", "raytracer", ROOT / "benchmarks/raytracer/rt.py")):
        dst = work / f"py-{prog}-{len(bins)}.py"
        shutil.copy(src, dst)
        step(lang, prog, "py_compile", [sys.executable, "-m", "py_compile", str(dst)], work)
        bins[(lang, prog)] = [sys.executable, str(dst)]
    return bins, rows


def argv(lang, prog, base, inp, args):
    """SPL apps take --input PATH -- ARGS; Python/Rust take PATH ARGS."""
    if lang.startswith("SPL"):
        return base + (["--input", inp] if inp else []) + (["--"] + args if args else [])
    return base + ([inp] if inp else []) + args


WORKLOADS = [
    # name, program, input file, args
    ("startup (sample, N=1)", "ledger", "sample.txt", ["1"]),
    ("ledger N=250", "ledger", "ledger.txt", ["250"]),
    ("ledger N=2000", "ledger", "ledger.txt", ["2000"]),
    ("raytracer 320x240", "raytracer", None, ["320", "240"]),
    # SPL runs map/keep on all cores when that pays; SPL_THREADS=1 gives the single-core figure.
    ("raytracer, SPL 1 core", "raytracer", None, ["320", "240"], {"SPL_THREADS": "1"}),
]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--round", required=True)
    ap.add_argument("--runs", type=int, default=7)
    ap.add_argument("--ai-dir", default="bench/ledger/ai_authored", help="folder with the AI-authored spl/, python/, rust/ of this round")
    a = ap.parse_args()
    global AI_DIR
    AI_DIR = a.ai_dir
    out_dir = ROOT / "bench" / "results" / a.round
    out_dir.mkdir(parents=True, exist_ok=True)
    work = Path(tempfile.mkdtemp(prefix="splbench-"))
    global MEMRUN
    MEMRUN = str(work / "memrun")
    try:
        subprocess.run(["rustc", "-O", "--edition", "2024", "-o", MEMRUN, str(ROOT / "bench/memrun.rs")], check=True)
        gen = subprocess.run([sys.executable, str(ROOT / "bench/ledger/gen_input.py"), "24000", "42"], capture_output=True, check=True).stdout
        (work / "ledger.txt").write_bytes(gen)
        digest = hashlib.sha256((work / "ledger.txt").read_bytes()).hexdigest()
        expected = (ROOT / "bench/ledger/ledger.sha256").read_text().split()[0]
        if digest != expected:
            sys.exit(f"generated ledger.txt sha256 {digest} != {expected}")
        shutil.copy(ROOT / "bench/ledger/sample.txt", work / "sample.txt")
        env = {
            "round": a.round, "date_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
            "git_commit": sh(["git", "rev-parse", "HEAD"], ROOT),
            "spl": sh([str(SPL), "--refine", "--dialect", "spl23", "--version"]),
            "rustc": sh(["rustc", "-V"]), "python": platform.python_version(),
            "os": platform.platform(), "cpu": next((l.split(":", 1)[1].strip() for l in open("/proc/cpuinfo") if l.startswith("model name")), "?"),
            "cores": os.cpu_count(), "runs": a.runs, "ai_dir": a.ai_dir, "ledger_sha256": digest,
        }
        bins, build_rows = build(work)
        raw, summary = [], []
        for wname, prog, inp, args, *extra in WORKLOADS:
            env = extra[0] if extra else None
            outputs = {}
            langs = [l for l in ("SPL", "SPL tuned", "SPL (AI)", "Rust", "Rust (AI)", "Python", "Python (AI)") if (l, prog) in bins]
            for lang in langs:
                cmd = argv(lang, prog, bins[(lang, prog)], inp, args)
                run_measured(cmd, work, env)  # warm-up (page cache, CPU frequency)
                samples = []
                for i in range(a.runs):
                    wall, cpu, rss, out = run_measured(cmd, work, env)
                    samples.append((wall, cpu, rss))
                    raw.append({"workload": wname, "lang": lang, "run": i + 1, "wall_ms": round(wall, 2), "cpu_ms": round(cpu, 2), "maxrss_kb": rss})
                outputs[lang] = out.rstrip(b"\n")
                walls = [s[0] for s in samples]
                summary.append({"workload": wname, "lang": lang, "median_ms": round(statistics.median(walls), 2),
                                "min_ms": round(min(walls), 2), "max_ms": round(max(walls), 2),
                                "median_cpu_ms": round(statistics.median(s[1] for s in samples), 2),
                                "maxrss_kb": max(s[2] for s in samples),
                                "output_sha256": hashlib.sha256(outputs[lang]).hexdigest()[:16]})
                print(summary[-1], flush=True)
            same = len(set(outputs.values())) == 1
            for row in summary[-len(langs):]:
                row["output_matches_python"] = same or outputs[row["lang"]] == outputs["Python"]
            if not same:
                print(f"WARNING: outputs differ for {wname}", flush=True)
        (out_dir / "env.json").write_text(json.dumps(env, indent=2) + "\n")
        for name, rows in (("raw.csv", raw), ("summary.csv", summary), ("builds.csv", build_rows)):
            with open(out_dir / name, "w", newline="") as fh:
                wr = csv.DictWriter(fh, fieldnames=list(rows[0]))
                wr.writeheader()
                wr.writerows(rows)
        print(f"wrote {out_dir}")
    finally:
        shutil.rmtree(work, ignore_errors=True)


main()
