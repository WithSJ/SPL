import random,sys
r=random.Random(int(sys.argv[2]));n=int(sys.argv[1])
out=[]
for _ in range(n):
    s="".join(r.choice("abAB ,.") for _ in range(r.randint(0,6)))
    out.append(s+s[::-1] if r.random()<0.4 else s)
print("\n".join(out))
