import random,sys
r=random.Random(int(sys.argv[2]));n=int(sys.argv[1])
out=[]
for _ in range(n):
    g=r.randint(1,10**4); out.append(f"{g*r.randint(1,10**8)} {g*r.randint(1,10**8)}")
print("\n".join(out))
