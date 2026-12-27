import random,sys
r=random.Random(int(sys.argv[2]));n=int(sys.argv[1])
w=r.randint(20,60)
print("\n".join("".join("#" if r.random()<0.4 else "." for _ in range(w)) for _ in range(max(1,n//20))))
