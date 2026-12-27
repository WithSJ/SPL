import sys
import re
import math

INT_RE = re.compile(r'-?[0-9]+')


def strict_int(s):
    if INT_RE.fullmatch(s) is None:
        return None
    return int(s)


def main():
    path = sys.argv[1]
    n = int(sys.argv[2]) if len(sys.argv) > 2 else 250
    with open(path, 'rb') as f:
        text = f.read().decode('utf-8')

    lines = 0
    valid = 0
    invalid = 0
    revenue = 0
    users = {}
    items = {}
    days = [0] * 91
    values = []

    for line in text.split('\n'):
        if line == '':
            continue
        lines += 1
        parts = line.split(',')
        ok = False
        if len(parts) == 5:
            day = strict_int(parts[0])
            qty = strict_int(parts[3])
            price = strict_int(parts[4])
            user = parts[1]
            item = parts[2]
            if (day is not None and qty is not None and price is not None
                    and 1 <= day <= 90 and 1 <= qty <= 50 and 1 <= price <= 100000
                    and user != '' and item != ''):
                ok = True
        if not ok:
            invalid += 1
            continue
        valid += 1
        v = qty * price
        revenue += v
        users[user] = users.get(user, 0) + v
        items[item] = items.get(item, 0) + qty
        days[day] += v
        values.append(v)

    out = []
    out.append('lines %d valid %d invalid %d' % (lines, valid, invalid))
    out.append('revenue %d' % revenue)
    out.append('users %d items %d' % (len(users), len(items)))
    out.append('top users')
    tu = sorted(users.items(), key=lambda kv: (-kv[1], kv[0].encode('utf-8')))
    for name, r in tu[:5]:
        out.append('%s %d' % (name, r))
    out.append('top items')
    ti = sorted(items.items(), key=lambda kv: (-kv[1], kv[0].encode('utf-8')))
    for name, q in ti[:5]:
        out.append('%s %d' % (name, q))

    best_d = 1
    for d in range(1, 91):
        if days[d] > days[best_d]:
            best_d = d
    out.append('best day %d %d' % (best_d, days[best_d]))

    streak = 1
    cur = 1
    for d in range(2, 91):
        if days[d] > days[d - 1]:
            cur += 1
        else:
            cur = 1
        if cur > streak:
            streak = cur
    out.append('streak %d' % streak)

    if valid > 0:
        s = 0.0
        for x in values:
            s += float(x)
        mean = s / valid
        sq = 0.0
        for x in values:
            dlt = float(x) - mean
            sq += dlt * dlt
        sd = math.sqrt(sq / valid)
        m_out = math.floor(mean * 100 + 0.5)
        s_out = math.floor(sd * 100 + 0.5)
    else:
        m_out = 0
        s_out = 0
    out.append('mean %d stddev %d' % (m_out, s_out))

    seed = revenue % 2147483646 + 1
    inf = float('inf')
    prev = None
    row = [0] * n
    for i in range(n):
        row = [0] * n
        for j in range(n):
            seed = seed * 48271 % 2147483647
            c = seed % 9 + 1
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

    body = ''.join(l + '\n' for l in out)
    h = 2166136261
    for b in body.encode('utf-8'):
        h = ((h ^ b) * 16777619) & 0xFFFFFFFF
    sys.stdout.buffer.write(body.encode('utf-8'))
    sys.stdout.buffer.write(('checksum %d\n' % h).encode('utf-8'))


main()
