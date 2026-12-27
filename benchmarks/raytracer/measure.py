"""Source size and lexeme counts for the three ray tracers.

Run from the repository root: python benchmarks/raytracer/measure.py
If the tiktoken package and its encodings are available locally, real
o200k_base and cl100k_base counts are printed too; otherwise only the
lexeme proxy (words, numbers and single punctuation marks) is shown.
"""
import re
from pathlib import Path

SETS = {
    "SPL app (main + rt)": ["examples/projects/raytracer/src/main.s20", "examples/projects/raytracer/src/rt.s20"],
    "SPL app + packages": ["examples/projects/raytracer/src/main.s20", "examples/projects/raytracer/src/rt.s20",
                           "packages/fixed/0.1.0/fixed.s20", "packages/vec3/0.1.0/vec3.s20", "packages/ppm/0.1.0/ppm.s20"],
    "Python": ["benchmarks/raytracer/rt.py"],
    "Rust": ["benchmarks/raytracer/rt.rs"],
}

def strip_comments(text, mark):
    return "\n".join(line for line in text.splitlines() if line.strip() and not line.lstrip().startswith(mark))

try:
    import tiktoken
    encodings = [tiktoken.get_encoding(n) for n in ("o200k_base", "cl100k_base")]
except Exception:
    encodings = []

header = "| Source | lines | bytes | lexemes |" + "".join(f" {e.name} |" for e in encodings)
print(header)
print("|" + " --- |" * (header.count("|") - 1))
for name, files in SETS.items():
    text = "\n".join(strip_comments(Path(f).read_text(encoding="utf-8"), "//" if f.endswith(".rs") else "#") for f in files)
    lexemes = len(re.findall(r"\w+|[^\w\s]", text))
    row = f"| {name} | {len(text.splitlines())} | {len(text.encode())} | {lexemes} |"
    row += "".join(f" {len(e.encode(text))} |" for e in encodings)
    print(row)
