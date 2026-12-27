"""Deterministic input for the calc task. Usage: python3 gen.py LINES SEED"""
import random, sys
lines, seed = int(sys.argv[1]), int(sys.argv[2])
rng = random.Random(seed)
names = [rng.choice("abcdefghijklmnopqrstuvwxyz") + "".join(rng.choice("abcdefghijklmnopqrstuvwxyz0123456789_") for _ in range(rng.randint(0, 6))) for _ in range(120)]
names = [n for n in names if n not in ("let", "print", "min", "max", "abs")]
defined = []
def sp():
    return " " * rng.choice((0, 1, 1, 1, 2))
def ex(d):
    r = rng.random()
    if d <= 0 or r < 0.25:
        if defined and rng.random() < 0.6: return rng.choice(defined) if rng.random() < 0.97 else rng.choice(names)
        x = rng.random()
        if x < 0.004: return rng.choice(('9223372036854775807', '99999999999999999999', '4000000000000000000'))
        return str(rng.choice((rng.randint(0, 9), rng.randint(0, 99), rng.randint(0, 999), rng.randint(0, 10**5))))
    if r < 0.35: return "-" + sp() + ex(d - 1)
    if r < 0.45: return "(" + sp() + ex(d - 1) + sp() + ")"
    if r < 0.52:
        f = rng.choice(("min", "max", "abs"))
        if f == "abs": return "abs(" + ex(d - 1) + ")"
        return f + "(" + ex(d - 1) + "," + sp() + ex(d - 1) + ")"
    op = rng.choice("+-*/%++--*")
    return ex(d - 1) + sp() + op + sp() + ex(d - 1)
out = []
for _ in range(lines):
    r = rng.random()
    if r < 0.03: out.append(""); continue
    if r < 0.05: out.append("# note " + str(rng.randint(0, 99))); continue
    e = ex(rng.randint(1, 6))
    if rng.random() < 0.03:  # syntax damage
        k = rng.randint(0, 4)
        e = [e + ")", "(" + e, e + " +", e.replace("(", "", 1) if "(" in e else e + "$", e + " 3"][k]
    if rng.random() < 0.45:
        n = rng.choice(names[:60])
        out.append(f"let {n}{sp()}={sp()}{e}")
        if n not in defined: defined.append(n)
    else:
        out.append(f"print{rng.choice((' ', ' ', '  ', ''))}{e}" if not e[0].isalnum() else f"print {e}")
sys.stdout.write("\n".join(out) + "\n")
