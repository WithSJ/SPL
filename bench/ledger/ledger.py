import math, re, sys

NUM = re.compile(r"-?[0-9]+\Z")

def report(text, n):
    lines = valid = 0
    revenue = 0
    user_rev, item_qty, day_rev = {}, {}, [0] * 91
    values = []
    for line in text.split("\n"):
        if not line:
            continue
        lines += 1
        f = line.split(",")
        if len(f) != 5 or not all(NUM.match(x) for x in (f[0], f[3], f[4])):
            continue
        day, user, item, qty, price = int(f[0]), f[1], f[2], int(f[3]), int(f[4])
        if not (1 <= day <= 90 and 1 <= qty <= 50 and 1 <= price <= 100000 and user and item):
            continue
        valid += 1
        v = qty * price
        revenue += v
        values.append(v)
        user_rev[user] = user_rev.get(user, 0) + v
        item_qty[item] = item_qty.get(item, 0) + qty
        day_rev[day] += v
    out = [f"lines {lines} valid {valid} invalid {lines - valid}", f"revenue {revenue}",
           f"users {len(user_rev)} items {len(item_qty)}", "top users"]
    out += [f"{k} {v}" for k, v in sorted(user_rev.items(), key=lambda kv: (-kv[1], kv[0]))[:5]]
    out.append("top items")
    out += [f"{k} {v}" for k, v in sorted(item_qty.items(), key=lambda kv: (-kv[1], kv[0]))[:5]]
    best = max(range(1, 91), key=lambda d: (day_rev[d], -d))
    out.append(f"best day {best} {day_rev[best]}")
    streak = run = 1
    for d in range(2, 91):
        run = run + 1 if day_rev[d] > day_rev[d - 1] else 1
        streak = max(streak, run)
    out.append(f"streak {streak}")
    mean = stddev = 0.0
    if valid:
        total = 0.0
        for v in values:
            total += float(v)
        mean = total / valid
        sq = 0.0
        for v in values:
            sq += (float(v) - mean) ** 2
        stddev = math.sqrt(sq / valid)
    out.append(f"mean {math.floor(mean * 100 + 0.5)} stddev {math.floor(stddev * 100 + 0.5)}")
    s = revenue % 2147483646 + 1
    prev = [0] * n
    for r in range(n):
        row = [0] * n
        for c in range(n):
            s = s * 48271 % 2147483647
            cost = s % 9 + 1
            if r == 0 and c == 0: row[c] = cost
            elif r == 0: row[c] = row[c - 1] + cost
            elif c == 0: row[c] = prev[c] + cost
            else: row[c] = min(row[c - 1], prev[c]) + cost
        prev = row
    out.append(f"path {prev[n - 1]}")
    body = "".join(x + "\n" for x in out)
    h = 2166136261
    for b in body.encode():
        h = ((h ^ b) * 16777619) % 4294967296
    return body + f"checksum {h}\n"

def main():
    n = int(sys.argv[2]) if len(sys.argv) > 2 else 250
    with open(sys.argv[1], encoding="utf-8") as fh:
        sys.stdout.write(report(fh.read(), max(1, n)))

main()
