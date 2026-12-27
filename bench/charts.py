"""Draw the round's charts as static SVG (standard library only).

Run from the repository root:  python3 bench/charts.py round1
Reads bench/results/ROUND/{summary.csv,tokens.csv,authoring.csv} and writes
bench/results/ROUND/{speed.svg,tokens.svg,memory.svg}.
Colors: the first four slots of a colorblind-checked categorical palette, in
fixed order; every bar also carries a direct value label.
"""
import csv, math, sys
from pathlib import Path

ROUND = sys.argv[1] if len(sys.argv) > 1 else "round1"
D = Path(__file__).resolve().parent / "results" / ROUND
COLORS = {"SPL": "#257de0", "SPL tuned": "#f47230", "Rust": "#00b894", "Python": "#f2a600"}
LANGS = list(COLORS)
INK, INK2, GRID = "#191919", "#666666", "#e5e5e5"
FONT = 'font-family="system-ui,-apple-system,Segoe UI,sans-serif"'


def esc(t):
    return str(t).replace("&", "&amp;").replace("<", "&lt;")


def svg(w, h, body, title):
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}" {FONT} role="img">'
            f'<title>{esc(title)}</title><rect width="{w}" height="{h}" fill="#ffffff"/>{body}</svg>\n')


def text(x, y, t, size=12, fill=INK, anchor="start", weight="normal"):
    return f'<text x="{x:.1f}" y="{y:.1f}" font-size="{size}" fill="{fill}" text-anchor="{anchor}" font-weight="{weight}">{esc(t)}</text>'


def bar(x, y, w, h, color):
    # 2px rounded data end; anchored at the baseline (left).
    w = max(w, 2)
    return f'<path d="M{x:.1f},{y:.1f} h{w-2:.1f} q2,0 2,2 v{h-4:.1f} q0,2 -2,2 h{-(w-2):.1f} z" fill="{color}"/>'


def legend(x, y, items):
    out = []
    for name, color in items:
        out.append(f'<rect x="{x}" y="{y-9}" width="10" height="10" rx="2" fill="{color}"/>' + text(x + 14, y, name, 12, INK2))
        x += 24 + 7 * len(name)
    return "".join(out)


def fmt_ms(v):
    return f"{v:,.0f} ms" if v >= 100 else f"{v:.1f} ms"


def speed(rows):
    workloads = list(dict.fromkeys(r["workload"] for r in rows))
    lo, hi = 1, 10000
    x0, x1, bh, gap = 200, 820, 14, 2
    y, body = 70, []
    scale = lambda v: x0 + (math.log10(v) - math.log10(lo)) / (math.log10(hi) - math.log10(lo)) * (x1 - x0)
    groups = []
    for wl in workloads:
        sub = {r["lang"]: float(r["median_ms"]) for r in rows if r["workload"] == wl}
        langs = [l for l in LANGS if l in sub]
        groups.append((wl, langs, sub))
    height = 70 + sum(len(g[1]) * (bh + gap) + 26 for g in groups) + 40
    for t in (1, 10, 100, 1000, 10000):
        gx = scale(t)
        body.append(f'<line x1="{gx:.1f}" y1="60" x2="{gx:.1f}" y2="{height-40}" stroke="{GRID}"/>')
        body.append(text(gx, height - 24, f"{t:,} ms", 11, INK2, "middle"))
    for wl, langs, sub in groups:
        body.append(text(x0 - 10, y + 10, wl, 12, INK, "end", "600"))
        for l in langs:
            v = sub[l]
            body.append(bar(x0, y, scale(v) - x0, bh, COLORS[l]))
            body.append(text(scale(v) + 6, y + 11, f"{l}: {fmt_ms(v)}", 11, INK2))
            y += bh + gap
        y += 26
    head = text(20, 26, "Run time, median of 7 runs (log scale, lower is better)", 15, INK, weight="600")
    head += legend(20, 48, [(l, COLORS[l]) for l in LANGS])
    return svg(900, height, head + "".join(body), "SPLBench-1 run time")


def memory(rows):
    sub = {r["lang"]: int(r["maxrss_kb"]) / 1024 for r in rows if r["workload"] == "ledger N=250"}
    langs = [l for l in LANGS if l in sub]
    x0, x1, bh, gap, y = 120, 700, 18, 4, 50
    top = max(sub.values()) * 1.15
    body = [text(20, 26, "Peak memory, ledger N=250 (MiB, lower is better)", 15, INK, weight="600")]
    for l in langs:
        body.append(text(x0 - 10, y + 13, l, 12, INK, "end"))
        w = sub[l] / top * (x1 - x0)
        body.append(bar(x0, y, w, bh, COLORS[l]))
        body.append(text(x0 + w + 6, y + 13, f"{sub[l]:.1f} MiB", 11, INK2))
        y += bh + gap
    return svg(780, y + 20, "".join(body), "SPLBench-1 peak memory")


def tokens(trows, arows):
    t = {r["name"]: r for r in trows}
    docs = int(t["SPL docs read by the AI author"]["o200k"])
    items = [("SPL (AI)", int(t["SPL (AI)"]["o200k"]), docs, COLORS["SPL"]),
             ("Python (AI)", int(t["Python (AI)"]["o200k"]), 0, COLORS["Python"]),
             ("Rust (AI)", int(t["Rust (AI)"]["o200k"]), 0, COLORS["Rust"])]
    x0, x1, bh, y = 120, 760, 22, 60
    top = max(s + c for _, s, c, _ in items) * 1.25
    sc = lambda v: v / top * (x1 - x0)
    body = [text(20, 26, "Tokens an AI must read or write (o200k BPE, lower is better)", 15, INK, weight="600"),
            legend(20, 46, [("program source", "#257de0"), ("SPL docs loaded first", "#a8a8a8")])]
    for name, s, c, _ in items:
        body.append(text(x0 - 10, y + 15, name, 12, INK, "end"))
        body.append(bar(x0, y, sc(s), bh, "#257de0"))
        if c:
            body.append(f'<rect x="{x0 + sc(s) + 2:.1f}" y="{y}" width="{sc(c) - 2:.1f}" height="{bh}" rx="2" fill="#a8a8a8"/>')
        label = f"{s:,} source" + (f" + {c:,} docs = {s + c:,}" if c else "")
        body.append(text(x0 + sc(s + c) + 6, y + 15, label, 11, INK2))
        y += bh + 8
    y += 10
    body.append(text(20, y + 10, "Whole AI session (subagent context at the end, includes a fixed system prompt):", 12, INK2))
    y += 20
    sess = {r["lang"]: int(r["session_tokens"]) for r in arows}
    stop = max(sess.values()) * 1.25
    for name in ("SPL", "Python", "Rust"):
        v = sess[name]
        w = v / stop * (x1 - x0)
        body.append(text(x0 - 10, y + 15, f"{name} (AI)", 12, INK, "end"))
        body.append(bar(x0, y, w, bh, COLORS[name]))
        body.append(text(x0 + w + 6, y + 15, f"{v:,}", 11, INK2))
        y += bh + 8
    return svg(900, y + 16, "".join(body), "SPLBench-1 tokens")


def main():
    rows = list(csv.DictReader(open(D / "summary.csv")))
    ref = [r for r in rows if "(AI)" not in r["lang"]]
    (D / "speed.svg").write_text(speed(ref))
    (D / "memory.svg").write_text(memory(ref))
    (D / "tokens.svg").write_text(tokens(list(csv.DictReader(open(D / "tokens.csv"))), list(csv.DictReader(open(D / "authoring.csv")))))
    print("wrote", D / "speed.svg", D / "memory.svg", D / "tokens.svg")


main()
