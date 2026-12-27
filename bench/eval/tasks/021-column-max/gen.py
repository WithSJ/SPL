import random,sys
r=random.Random(int(sys.argv[2]));n=int(sys.argv[1])
c=r.randint(1,12)
print("\n".join(" ".join(str(r.randint(-10**6,10**6)) for _ in range(c)) for _ in range(n)))
