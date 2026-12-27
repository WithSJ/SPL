"""Reference answer for bench/v3/graph/TASK.md (correctness oracle)."""
import heapq, sys

def run(text):
    it = iter(text.split("\n"))
    n, m, q = map(int, next(it).split())
    edges = [tuple(map(int, next(it).split())) for _ in range(m)]
    qs = [tuple(map(int, next(it).split())) for _ in range(q)]
    adj = [[] for _ in range(n)]
    deg = [0] * n
    for u, v, w in edges:
        adj[u].append((v, w)); adj[v].append((u, w)); deg[u] += 1; deg[v] += 1
    par = list(range(n))
    def find(x):
        while par[x] != x:
            par[x] = par[par[x]]; x = par[x]
        return x
    forest = 0
    for u, v, w in sorted(edges, key=lambda e: e[2]):
        a, b = find(u), find(v)
        if a != b: par[a] = b; forest += w
    sizes = {}
    for x in range(n): r = find(x); sizes[r] = sizes.get(r, 0) + 1
    out = [f"components {len(sizes)} largest {max(sizes.values())}"]
    for s, t in qs:
        dist = {s: 0}; pq = [(0, s)]; ans = -1
        while pq:
            d, x = heapq.heappop(pq)
            if d > dist[x]: continue
            if x == t: ans = d; break
            for y, w in adj[x]:
                nd = d + w
                if nd < dist.get(y, 1 << 62): dist[y] = nd; heapq.heappush(pq, (nd, y))
        out.append(f"{s} {t} {ans}")
    best = max(range(n), key=lambda x: (deg[x], -x))
    out.append(f"degree {best} {deg[best]}")
    out.append(f"forest {forest}")
    body = "".join(x + "\n" for x in out)
    h = 2166136261
    for b in body.encode(): h = ((h ^ b) * 16777619) % 4294967296
    return body + f"checksum {h}\n"

sys.stdout.write(run(open(sys.argv[1], encoding="utf-8").read()))
