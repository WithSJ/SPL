import random,sys
r=random.Random(int(sys.argv[2]));n=int(sys.argv[1])
w=lambda:"".join(r.choice("abcdefghij") for _ in range(r.randint(1,12)))
print("\n".join(" ".join(w() for _ in range(r.randint(0,7))) for _ in range(n)))
