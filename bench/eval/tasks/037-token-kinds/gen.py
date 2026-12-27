import random,sys
r=random.Random(int(sys.argv[2]));n=int(sys.argv[1])
print("\n".join(" ".join(r.choice(["12","007","abc","Hi","a1","--","x.y","9"]) for _ in range(r.randint(0,8))) for _ in range(n)))
