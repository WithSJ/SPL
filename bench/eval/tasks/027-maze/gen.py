import random,sys
r=random.Random(int(sys.argv[2]));n=int(sys.argv[1])
w=r.randint(20,60);h=max(2,n//20)
g=[["#" if r.random()<0.3 else "." for _ in range(w)] for _ in range(h)]
g[0][0]="S";g[h-1][w-1]="E"
print("\n".join("".join(x) for x in g))
