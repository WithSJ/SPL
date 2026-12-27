"""Deterministic input for the life task. Usage: python3 gen.py W H STEPS SEED"""
import random, sys
w, h, steps, seed = (int(a) for a in sys.argv[1:5])
rng = random.Random(seed)
rows = []
for y in range(h):
    dense = 0.35 if (y // 32) % 2 == 0 else 0.08
    rows.append("".join("#" if rng.random() < dense else "." for _ in range(w)))
sys.stdout.write(f"{w} {h} {steps}\n" + "\n".join(rows) + "\n")
