"""Reference answer for bench/v3/calc/TASK.md (correctness oracle, not a contestant)."""
import sys

MIN, MAX = -(1 << 63), (1 << 63) - 1
KW = {"let", "print", "min", "max", "abs"}

class Err(Exception):
    pass

def lex(s):
    toks, i = [], 0
    while i < len(s):
        c = s[i]
        if c == " ":
            i += 1
        elif c.isascii() and c.isdigit():
            j = i
            while j < len(s) and s[j].isascii() and s[j].isdigit(): j += 1
            toks.append(("int", int(s[i:j]))); i = j
        elif "a" <= c <= "z":
            j = i
            while j < len(s) and (("a" <= s[j] <= "z") or (s[j].isascii() and s[j].isdigit()) or s[j] == "_"): j += 1
            toks.append(("name", s[i:j])); i = j
        elif c in "+-*/%(),=":
            toks.append((c, c)); i += 1
        else:
            raise Err("syntax")
    return toks

def parse(toks):
    pos = 0
    def peek():
        return toks[pos][0] if pos < len(toks) else None
    def eat(k):
        nonlocal pos
        if peek() != k: raise Err("syntax")
        pos += 1
        return toks[pos - 1][1]
    def expr():
        n = term()
        while peek() in ("+", "-"):
            op = eat(peek()); n = (op, n, term())
        return n
    def term():
        n = unary()
        while peek() in ("*", "/", "%"):
            op = eat(peek()); n = (op, n, unary())
        return n
    def unary():
        if peek() == "-":
            eat("-"); return ("neg", unary())
        return primary()
    def primary():
        k = peek()
        if k == "int": return ("int", eat("int"))
        if k == "(":
            eat("("); n = expr(); eat(")"); return n
        if k == "name":
            name = eat("name")
            if name in ("min", "max"):
                eat("("); a = expr(); eat(","); b = expr(); eat(")"); return (name, a, b)
            if name == "abs":
                eat("("); a = expr(); eat(")"); return ("abs", a)
            if name in KW: raise Err("syntax")
            return ("var", name)
        raise Err("syntax")
    if peek() == "name" and toks[0][1] == "let":
        eat("name")
        if peek() != "name" or toks[pos][1] in KW: raise Err("syntax")
        name = eat("name"); eat("="); e = expr()
        if pos != len(toks): raise Err("syntax")
        return ("let", name, e)
    if peek() == "name" and toks[0][1] == "print":
        eat("name"); e = expr()
        if pos != len(toks): raise Err("syntax")
        return ("print", e)
    raise Err("syntax")

def chk(v):
    if v < MIN or v > MAX: raise Err("overflow")
    return v

def ev(n, env):
    k = n[0]
    if k == "int": return chk(n[1])
    if k == "var":
        if n[1] not in env: raise Err("undefined")
        return env[n[1]]
    if k == "neg": return chk(-ev(n[1], env))
    if k == "abs": return chk(abs(ev(n[1], env)))
    a = ev(n[1], env); b = ev(n[2], env)
    if k == "+": return chk(a + b)
    if k == "-": return chk(a - b)
    if k == "*": return chk(a * b)
    if k == "min": return min(a, b)
    if k == "max": return max(a, b)
    if b == 0: raise Err("divzero")
    q = abs(a) // abs(b)
    q = q if (a >= 0) == (b >= 0) else -q
    if k == "/": return chk(q)
    chk(q)
    return a - b * q

def run(text):
    env, out, stmts, errs = {}, [], 0, 0
    for ln, line in enumerate(text.split("\n"), 1):
        s = line.strip(" ")
        if not s or s.startswith("#"): continue
        stmts += 1
        try:
            st = parse(lex(line))
            v = ev(st[-1], env)
            if st[0] == "let": env[st[1]] = v
            else: out.append(str(v))
        except Err as e:
            errs += 1; out.append(f"error {ln} {e}")
    out.append(f"lines {stmts} errors {errs} vars {len(env)}")
    body = "".join(x + "\n" for x in out)
    h = 2166136261
    for b in body.encode(): h = ((h ^ b) * 16777619) % 4294967296
    return body + f"checksum {h}\n"

sys.setrecursionlimit(10000)
sys.stdout.write(run(open(sys.argv[1], encoding="utf-8").read()))
