import random,sys
r=random.Random(int(sys.argv[2]));n=int(sys.argv[1])
print("\n".join(f"{r.randint(2,36)} {r.choice([0,r.randint(0,99),r.randint(0,2**62-1)])}" for _ in range(n)))
