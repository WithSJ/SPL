import random,sys
r=random.Random(int(sys.argv[2]));n=int(sys.argv[1])
print("\n".join(str(r.randint(0,9)) for _ in range(n)))
