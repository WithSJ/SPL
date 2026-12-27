import random,sys
r=random.Random(int(sys.argv[2]));n=int(sys.argv[1])
print("\n".join("".join(r.choice("abcdeQRSTU xyz,.1") for _ in range(r.randint(0,40))) for _ in range(n)))
