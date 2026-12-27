import random,sys
r=random.Random(int(sys.argv[2]));n=int(sys.argv[1]);w=["w%d"%i for i in range(200)]
print("\n".join(" ".join(r.choice(w) for _ in range(10)) for _ in range(n)))
