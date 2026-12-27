import random,sys
r=random.Random(int(sys.argv[2]));n=int(sys.argv[1])
v=0;out=[]
for _ in range(n):
    v=v+r.randint(1,5) if r.random()<0.8 else r.randint(-100,100); out.append(str(v))
print("\n".join(out))
