# Same scene and features as examples/projects/raytracer, idiomatic Python floats.
import math, sys

def add(a, b): return (a[0]+b[0], a[1]+b[1], a[2]+b[2])
def sub(a, b): return (a[0]-b[0], a[1]-b[1], a[2]-b[2])
def mul(a, b): return (a[0]*b[0], a[1]*b[1], a[2]*b[2])
def scale(a, k): return (a[0]*k, a[1]*k, a[2]*k)
def dot(a, b): return a[0]*b[0] + a[1]*b[1] + a[2]*b[2]
def norm(a): return math.sqrt(dot(a, a))
def unit(a):
    n = norm(a)
    return scale(a, 1/n) if n else a
def lerp(a, b, t): return add(a, scale(sub(b, a), t))
def reflect(d, n): return sub(d, scale(n, 2*dot(d, n)))

EPS, FLOOR = 0.001, -1.0
SCENE = [((0, 0, 3), 1, (0.9, 0.2, 0.2), 0), ((2.2, 0, 4.2), 1, (0.2, 0.8, 0.3), 0.5),
         ((-2.2, 0, 4), 1, (0.2, 0.3, 0.9), 0), ((0.6, -0.6, 1.8), 0.4, (0.95, 0.95, 0.95), 0)]
LAMP, EYE = (-5, 4, 1), (0, 0, -3)

def hit_sphere(o, d, s):
    oc = sub(o, s[0])
    b = dot(oc, d)
    disc = b*b - (dot(oc, oc) - s[1]*s[1])
    if disc < 0: return -1
    r = math.sqrt(disc)
    for t in (-b - r, -b + r):
        if t > EPS: return t
    return -1

def look(o, d):
    best = (-1, -1)
    if d[1] < 0:
        t = (FLOOR - o[1]) / d[1]
        if t > EPS: best = (t, -2)
    for i, s in enumerate(SCENE):
        t = hit_sphere(o, d, s)
        if t > 0 and (best[1] == -1 or t < best[0]): best = (t, i)
    return best

def normal(p, i): return (0, 1, 0) if i == -2 else unit(sub(p, SCENE[i][0]))
def albedo(p, i):
    if i >= 0: return SCENE[i][2]
    return (0.9,)*3 if (math.floor(p[0]) + math.floor(p[2])) % 2 == 0 else (0.2,)*3
def sky(d): return lerp((1, 1, 1), (0.5, 0.7, 1), min(max(d[1], 0), 1))

def lit(p, d, i):
    n = normal(p, i)
    l = sub(LAMP, p)
    u = unit(l)
    t, j = look(add(p, scale(n, 0.01)), u)
    shadow = j != -1 and t < norm(l)
    c = scale(albedo(p, i), 0.1 + (0 if shadow else 0.9*max(0, dot(n, u))))
    if shadow or i < 0: return c
    s = 0.6 * max(0, dot(reflect(scale(u, -1), n), scale(d, -1))) ** 16
    return add(c, (s, s, s))

def direct(o, d):
    t, i = look(o, d)
    return sky(d) if i == -1 else lit(add(o, scale(d, t)), d, i)

def trace(o, d):
    t, i = look(o, d)
    if i == -1: return sky(d)
    p = add(o, scale(d, t))
    c = lit(p, d, i)
    m = SCENE[i][3] if i >= 0 else 0
    if m <= 0: return c
    n = normal(p, i)
    return lerp(c, direct(add(p, scale(n, 0.01)), reflect(d, n)), m)

def pixel(x, y, w, h):
    c = (0, 0, 0)
    for a in (0, 1):
        for b in (0, 1):
            u = (4*x + 2*a + 1 - 2*w) / (2*h)
            v = (2*h - 4*y - 2*b - 1) / (2*h) - 0.15
            c = add(c, trace(EYE, unit((u, v, 2))))
    return " ".join(str(int(min(max(math.sqrt(k/4), 0), 1) * 255)) for k in c)

w, h = (int(a) for a in (sys.argv[1:3] or (160, 120)))
print(f"P3\n{w} {h} 255")
print("\n".join(pixel(x, y, w, h) for y in range(h) for x in range(w)))
