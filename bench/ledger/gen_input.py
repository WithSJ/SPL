"""Deterministic input generator for SPLBench-1 (seed fixed, no dependencies).
Usage: python3 gen_input.py LINES SEED > ledger.txt"""
import random, sys

def main():
    lines, seed = int(sys.argv[1]), int(sys.argv[2])
    rng = random.Random(seed)
    syl = ["ka", "ri", "mo", "sa", "ne", "ta", "lu", "vi", "do", "pa", "zen", "gor"]
    users = sorted({"".join(rng.choice(syl) for _ in range(rng.randint(2, 4))) for _ in range(500)})
    items = sorted({"".join(rng.choice(syl) for _ in range(rng.randint(2, 3))) + "x" for _ in range(80)})
    out = []
    for _ in range(lines):
        day = rng.randint(1, 90)
        u = rng.choice(users[: rng.randint(1, len(users))])  # skewed toward early names
        it = rng.choice(items)
        qty = rng.randint(1, 50)
        price = rng.randint(1, 100000) if rng.random() < 0.2 else rng.randint(50, 5000)
        r = rng.random()
        if r < 0.004: out.append(f"{day},{u},{it},{qty}")             # 4 fields
        elif r < 0.008: out.append(f"{day},{u},{it},{qty}x,{price}")   # bad number
        elif r < 0.012: out.append(f"{day + 90},{u},{it},{qty},{price}")  # day out of range
        elif r < 0.014: out.append(f"{day},,{it},{qty},{price}")       # empty user
        elif r < 0.016: out.append(f"{day},{u},{it},{qty},{price},extra")
        elif r < 0.018: out.append(f"{day},{u},{it},0,{price}")        # qty out of range
        elif r < 0.020: out.append("")                                 # blank line
        else: out.append(f"{day},{u},{it},{qty},{price}")
    sys.stdout.write("\n".join(out) + "\n")

main()
