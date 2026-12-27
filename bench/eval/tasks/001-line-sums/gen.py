import random,sys
r=random.Random(int(sys.argv[2]));n=int(sys.argv[1])
print("\n".join(" ".join(str(r.randint(-1000,1000)) for _ in range(r.randint(0,8))) for _ in range(n)))
