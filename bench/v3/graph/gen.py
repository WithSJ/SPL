"""Deterministic input for the graph task. Usage: python3 gen.py N M Q SEED"""
import random, sys
n, m, q, seed = (int(a) for a in sys.argv[1:5])
rng = random.Random(seed)
out = [f"{n} {m} {q}"]
for _ in range(m):
    u = rng.randrange(n)
    # mostly local edges, so there are long paths and several components
    v = (u + rng.randint(-40, 40)) % n if rng.random() < 0.9 else rng.randrange(n)
    if rng.random() < 0.002: v = u
    out.append(f"{u} {v} {rng.randint(1, 1000)}")
for _ in range(q):
    s = rng.randrange(n)
    out.append(f"{s} {s if rng.random() < 0.05 else rng.randrange(n)}")
sys.stdout.write("\n".join(out) + "\n")
