import random,sys
r=random.Random(int(sys.argv[2]));n=int(sys.argv[1])
k=max(2,n//4);names=["t"+"".join(r.choice("abcdefgh") for _ in range(3))+str(i) for i in range(k)]
r.shuffle(names);out=[]
for _ in range(n):
    i=r.randint(0,k-2);j=r.randint(i+1,k-1);out.append(f"{names[i]} {names[j]}")
if r.random()<0.0: pass
print("\n".join(out))
