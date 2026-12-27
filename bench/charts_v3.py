"""Draw round 3 charts (SPL vs Rust) as static SVG, standard library only.

Run from the repository root:  python3 bench/charts_v3.py round3
Reads bench/results/ROUND/{summary.csv,tokens.csv,authoring.csv} and writes
speed.svg, memory.svg, tokens.svg and authoring.svg there.
"""
import csv, math, sys
from pathlib import Path

ROUND = sys.argv[1] if len(sys.argv) > 1 else "round3"
D = Path(__file__).resolve().parent / "results" / ROUND
C = {"SPL": "#257de0", "SPL 1 core": "#f47230", "Rust": "#00b894", "SPL docs": "#a8a8a8"}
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
    w = max(w, 2)
    return f'<path d="M{x:.1f},{y:.1f} h{w-2:.1f} q2,0 2,2 v{h-4:.1f} q0,2 -2,2 h{-(w-2):.1f} z" fill="{color}"/>'


def legend(x, y, items):
    out = []
    for name, color in items:
        out.append(f'<rect x="{x}" y="{y-9}" width="10" height="10" rx="2" fill="{color}"/>' + text(x + 14, y, name, 12, INK2))
        x += 24 + 7 * len(name)
    return "".join(out)


def grouped(title, groups, series, fmt, log=False, lo=1, hi=1000, unit=""):
    """groups: [(label, {series: value})]; horizontal bars, one row per series."""
    x0, x1, bh, gap = 190, 760, 14, 2
    top = max(v for _, vals in groups for v in vals.values()) * 1.2
    if log:
        scale = lambda v: x0 + (math.log10(max(v, lo)) - math.log10(lo)) / (math.log10(hi) - math.log10(lo)) * (x1 - x0)
    else:
        scale = lambda v: x0 + v / top * (x1 - x0)
    rows = sum(len([s for s in series if s in vals]) for _, vals in groups)
    height = 70 + rows * (bh + gap) + len(groups) * 22 + (40 if log else 10)
    body = [text(20, 26, title, 15, INK, weight="600"), legend(20, 48, [(s, C[s]) for s in series])]
    if log:
        t = lo
        while t <= hi:
            body.append(f'<line x1="{scale(t):.1f}" y1="60" x2="{scale(t):.1f}" y2="{height-40}" stroke="{GRID}"/>')
            body.append(text(scale(t), height - 24, f"{t:,}{unit}", 11, INK2, "middle"))
            t *= 10
    y = 70
    for label, vals in groups:
        body.append(text(x0 - 10, y + 10, label, 12, INK, "end", "600"))
        for s in series:
            if s not in vals:
                continue
            v = vals[s]
            body.append(bar(x0, y, scale(v) - x0, bh, C[s]))
            body.append(text(scale(v) + 6, y + 11, fmt(s, v), 11, INK2))
            y += bh + gap
        y += 22
    return svg(900, height, "".join(body), title)


def main():
    summ = list(csv.DictReader(open(D / "summary.csv")))
    wl = list(dict.fromkeys(r["workload"] for r in summ))
    get = lambda w, l, k: float(next(r[k] for r in summ if r["workload"] == w and r["lang"] == l))
    ms = lambda v: f"{v:,.0f} ms" if v >= 100 else f"{v:.1f} ms"
    sp = [(w, {l: get(w, l, "median_ms") for l in ("SPL", "SPL 1 core", "Rust")}) for w in wl]
    (D / "speed.svg").write_text(grouped("Run time, median of 7 runs (log scale, lower is better)", sp,
                                         ["SPL", "SPL 1 core", "Rust"], lambda s, v: f"{s}: {ms(v)}", log=True, lo=1, hi=1000, unit=" ms"))
    mem = [(w, {l: get(w, l, "maxrss_kb") / 1024 for l in ("SPL", "Rust")}) for w in wl]
    (D / "memory.svg").write_text(grouped("Peak memory (MiB, lower is better)", mem, ["SPL", "Rust"], lambda s, v: f"{v:.1f} MiB"))
    tok = list(csv.DictReader(open(D / "tokens.csv")))
    tg = []
    for t in dict.fromkeys(r["task"] for r in tok):
        s = next(r for r in tok if r["task"] == t and r["lang"] == "SPL")
        r_ = next(r for r in tok if r["task"] == t and r["lang"] == "Rust")
        tg.append((t, {"SPL": int(s["o200k"]), "SPL docs": int(s["docs_o200k"]), "Rust": int(r_["o200k"])}))
    (D / "tokens.svg").write_text(grouped("Tokens: program written by a fresh AI, and SPL docs it read (o200k)", tg,
                                          ["SPL", "SPL docs", "Rust"], lambda s, v: f"{v:,}"))
    au = list(csv.DictReader(open(D / "authoring.csv")))
    ag = []
    for t in dict.fromkeys(r["task"] for r in au):
        s = next(r for r in au if r["task"] == t and r["lang"] == "SPL")
        r_ = next(r for r in au if r["task"] == t and r["lang"] == "Rust")
        ag.append((t, {"SPL": float(s["wall_s"]), "Rust": float(r_["wall_s"])}))
    att = {(r["task"], r["lang"]): (r["attempts"], r["failures"]) for r in au}
    (D / "authoring.svg").write_text(grouped("AI time to a passing program (seconds, lower is better)", ag, ["SPL", "Rust"],
                                             lambda s, v: f"{v:,.0f} s", ))
    # add attempts to labels: re-render with attempts in the value text
    ag_fmt = lambda task: (lambda s, v: f"{v:,.0f} s, {att[(task, s)][0]} tries, {att[(task, s)][1]} failed")
    body_groups = [(t, vals) for t, vals in ag]
    out = []
    x0, x1, bh, gap, y = 190, 760, 14, 2, 70
    top = max(v for _, vals in body_groups for v in vals.values()) * 1.35
    out.append(text(20, 26, "AI time to a passing program (seconds, lower is better)", 15, INK, weight="600"))
    out.append(legend(20, 48, [("SPL", C["SPL"]), ("Rust", C["Rust"])]))
    for t, vals in body_groups:
        out.append(text(x0 - 10, y + 10, t, 12, INK, "end", "600"))
        for s in ("SPL", "Rust"):
            w = vals[s] / top * (x1 - x0)
            out.append(bar(x0, y, w, bh, C[s]))
            out.append(text(x0 + w + 6, y + 11, ag_fmt(t)(s, vals[s]), 11, INK2))
            y += bh + gap
        y += 22
    (D / "authoring.svg").write_text(svg(900, y, "".join(out), "AI authoring time"))
    print("wrote", ", ".join(str(D / f) for f in ("speed.svg", "memory.svg", "tokens.svg", "authoring.svg")))


main()
