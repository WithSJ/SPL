import random,sys
r=random.Random(int(sys.argv[2]));n=int(sys.argv[1])
print("\n".join("".join(r.choice("abcdefghijklmnopqrstuvwxyz") for _ in range(r.randint(0,10))) for _ in range(n)))
