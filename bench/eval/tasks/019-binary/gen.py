import random,sys
r=random.Random(int(sys.argv[2]));n=int(sys.argv[1])
print("\n".join(str(r.choice([0,1,r.randint(0,1000),r.randint(0,2**62-1)])) for _ in range(n)))
