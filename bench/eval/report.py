#!/usr/bin/env python3
"""Turns attempts.jsonl (or replay.jsonl) into a short Markdown table.

  report.py RESULTS_DIR [PREVIOUS_DIR]
"""
import json, os, sys

def load(d):
    for name in ["attempts.jsonl", "replay.jsonl"]:
        p = os.path.join(d, name)
        if os.path.exists(p):
            rows = [json.loads(l) for l in open(p) if l.strip()]
            return rows[0].get("meta", {}), [r for r in rows if "task" in r]
    sys.exit(f"no results in {d}")

def score(rows):
    out = {}
    for lang in sorted({r["lang"] for r in rows}):
        mine = [r for r in rows if r["lang"] == lang]
        tasks = sorted({r["task"] for r in mine})
        first = sum(any(r["task"] == t and r["attempt"] == 1 and r["passed"] for r in mine) for t in tasks)
        passed = [t for t in tasks if any(r["task"] == t and r["passed"] for r in mine)]
        api = [sum(r.get("input_tokens", 0) + r.get("output_tokens", 0) for r in mine if r["task"] == t) for t in passed]
        prog = [next(r["program_tokens"] for r in reversed(mine) if r["task"] == t) for t in passed]
        out[lang] = {"tasks": len(tasks), "first": first, "passed": len(passed),
            "api": round(sum(api) / len(api)) if api else 0, "program": round(sum(prog) / len(prog)) if prog else 0,
            "exact": all(r.get("exact_tokens", True) for r in mine)}
    return out

def main():
    meta, rows = load(sys.argv[1])
    now = score(rows)
    before = score(load(sys.argv[2])[1]) if len(sys.argv) > 2 else {}
    lines = [f"# AI eval {meta.get('date', '')}", "",
             f"Model: {meta.get('model') or 'replay of stored programs'}. Input size {meta.get('size')}, seed {meta.get('seed')}.", "",
             "| Language | Tasks | First try passed | Passed | Tokens per passed task | Program tokens |", "| --- | --- | --- | --- | --- | --- |"]
    for lang, s in now.items():
        b = before.get(lang)
        change = f" ({s['first'] - b['first']:+d})" if b else ""
        note = "" if s["exact"] else " (estimated)"
        lines.append(f"| {lang} | {s['tasks']} | {s['first']}{change} | {s['passed']} | {s['api'] or '-'} | {s['program']}{note} |")
    print("\n".join(lines))

if __name__ == "__main__":
    main()
