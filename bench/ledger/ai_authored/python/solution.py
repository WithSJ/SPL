import sys
import re
import math

INT_RE = re.compile(r'-?[0-9]+')


def parse_int(s):
    if INT_RE.fullmatch(s) is None:
        return None
    return int(s)


def main():
    path = sys.argv[1]
    n = int(sys.argv[2]) if len(sys.argv) > 2 else 250
    if n < 1:
        n = 1
    with open(path, 'rb') as f:
        text = f.read().decode('utf-8')

    lines = 0
    valid = 0
    values = []
    user_rev = {}
    item_qty = {}
    day_rev = [0] * 91
    for line in text.split('\n'):
        if line == '':
            continue
        lines += 1
        fields = line.split(',')
        if len(fields) != 5:
            continue
        d, user, item, q, p = fields
        d = parse_int(d)
        q = parse_int(q)
        p = parse_int(p)
        if d is None or q is None or p is None:
            continue
        if not (1 <= d <= 90 and 1 <= q <= 50 and 1 <= p <= 100000):
            continue
        if user == '' or item == '':
            continue
        valid += 1
        v = q * p
        values.append(v)
        user_rev[user] = user_rev.get(user, 0) + v
        item_qty[item] = item_qty.get(item, 0) + q
        day_rev[d] += v

    invalid = lines - valid
    revenue = sum(values)
    out = []
    out.append('lines %d valid %d invalid %d' % (lines, valid, invalid))
    out.append('revenue %d' % revenue)
    out.append('users %d items %d' % (len(user_rev), len(item_qty)))
    out.append('top users')
    for name, r in sorted(user_rev.items(), key=lambda kv: (-kv[1], kv[0].encode('utf-8')))[:5]:
        out.append('%s %d' % (name, r))
    out.append('top items')
    for name, r in sorted(item_qty.items(), key=lambda kv: (-kv[1], kv[0].encode('utf-8')))[:5]:
        out.append('%s %d' % (name, r))
    best_d = 1
    for d in range(1, 91):
        if day_rev[d] > day_rev[best_d]:
            best_d = d
    out.append('best day %d %d' % (best_d, day_rev[best_d]))
    streak = 1
    cur = 1
    for d in range(2, 91):
        if day_rev[d] > day_rev[d - 1]:
            cur += 1
        else:
            cur = 1
        if cur > streak:
            streak = cur
    out.append('streak %d' % streak)
    if valid > 0:
        total = 0.0
        for x in values:
            total += float(x)
        mean = total / valid
        sq = 0.0
        for x in values:
            dx = float(x) - mean
            sq += dx * dx
        std = math.sqrt(sq / valid)
    else:
        mean = 0.0
        std = 0.0
    out.append('mean %d stddev %d' % (math.floor(mean * 100 + 0.5), math.floor(std * 100 + 0.5)))

    s = revenue % 2147483646 + 1
    prev = [0] * n
    INF = float('inf')
    for i in range(n):
        row = [0] * n
        for j in range(n):
            s = s * 48271 % 2147483647
            c = s % 9 + 1
            if i == 0 and j == 0:
                row[j] = c
            elif i == 0:
                row[j] = row[j - 1] + c
            elif j == 0:
                row[j] = prev[j] + c
            else:
                a = prev[j]
                b = row[j - 1]
                row[j] = (a if a < b else b) + c
        prev = row
    out.append('path %d' % prev[n - 1])

    body = ''.join(x + '\n' for x in out)
    h = 2166136261
    for b in body.encode('utf-8'):
        h = ((h ^ b) * 16777619) & 0xFFFFFFFF
    sys.stdout.buffer.write((body + 'checksum %d\n' % h).encode('utf-8'))


main()
