import random,sys
r=random.Random(int(sys.argv[2]));n=int(sys.argv[1])
print("\n".join(str(r.randint(0,25))+" "+"".join(r.choice("abcxyzABCXYZ .,!09") for _ in range(r.randint(0,30))) for _ in range(n)))
