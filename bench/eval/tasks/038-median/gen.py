import random,sys
r=random.Random(int(sys.argv[2]));n=int(sys.argv[1])
print("\n".join(" ".join(str(r.randint(-100,100)) for _ in range(r.randint(1,9))) for _ in range(n)))
