import random,sys
r=random.Random(int(sys.argv[2]));n=int(sys.argv[1])
out=[]
for _ in range(n):
    a=r.randint(0,10*n); out.append(f"{a} {a+r.randint(0,15)}")
print("\n".join(out))
