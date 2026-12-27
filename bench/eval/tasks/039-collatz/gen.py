import random,sys
r=random.Random(int(sys.argv[2]));n=int(sys.argv[1])
print("\n".join(str(r.randint(1,10**6)) for _ in range(n)))
