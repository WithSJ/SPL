"""Reference answer for bench/v3/life/TASK.md (correctness oracle)."""
import sys

def fnv(b):
    h = 2166136261
    for x in b: h = ((h ^ x) * 16777619) % 4294967296
    return h

def run(text):
    lines = text.split("\n")
    w, h, steps = map(int, lines[0].split())
    g = [[1 if c == "#" else 0 for c in lines[1 + y]] for y in range(h)]
    out = []
    for gen in range(steps + 1):
        if gen % 10 == 0: out.append(f"gen {gen} pop {sum(map(sum, g))}")
        if gen == steps: break
        ng = []
        for y in range(h):
            up, row, dn = g[(y - 1) % h], g[y], g[(y + 1) % h]
            nr = []
            for x in range(w):
                l, r = (x - 1) % w, (x + 1) % w
                n = up[l] + up[x] + up[r] + row[l] + row[r] + dn[l] + dn[x] + dn[r]
                nr.append(1 if n == 3 or (n == 2 and row[x]) else 0)
            ng.append(nr)
        g = ng
    cells = [(x, y) for y in range(h) for x in range(w) if g[y][x]]
    if cells:
        xs = [c[0] for c in cells]; ys = [c[1] for c in cells]
        out.append(f"bbox {min(xs)} {min(ys)} {max(xs)} {max(ys)}")
    else:
        out.append("bbox none")
    out.append(f"grid {fnv(''.join(''.join('#' if c else '.' for c in r) + chr(10) for r in g).encode())}")
    body = "".join(x + "\n" for x in out)
    return body + f"checksum {fnv(body.encode())}\n"

sys.stdout.write(run(open(sys.argv[1], encoding="utf-8").read()))
