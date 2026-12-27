import random,sys
r=random.Random(int(sys.argv[2]));n=int(sys.argv[1])
def good(d):
    if d==0 or r.random()<0.3: return ""
    o,c=r.choice(["()","[]","{}"]); return o+good(d-1)+c+good(d-1)
print("\n".join((good(4) if r.random()<0.5 else "".join(r.choice("()[]{}") for _ in range(r.randint(0,12)))) for _ in range(n)))
