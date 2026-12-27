import random,sys
r=random.Random(int(sys.argv[2]));n=int(sys.argv[1])
out=[]
for _ in range(n):
    k=r.randint(0,8); s=str(r.randint(0,999))
    for _ in range(k): s+=" "+r.choice("+-*")+" "+str(r.randint(0,999))
    out.append(s)
print("\n".join(out))
