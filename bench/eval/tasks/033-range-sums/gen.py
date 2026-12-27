import random,sys
r=random.Random(int(sys.argv[2]));n=int(sys.argv[1])
k=max(1,n);v=[str(r.randint(-1000,1000)) for _ in range(k)]
print(" ".join(v))
for _ in range(n):
    a=r.randint(0,k-1);b=r.randint(a,k-1);print(a,b)
