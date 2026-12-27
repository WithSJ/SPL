import random,sys
r=random.Random(int(sys.argv[2]));n=int(sys.argv[1])
w=r.randint(1,30)
print("\n".join("".join(r.choice("ab.#") for _ in range(w)) for _ in range(max(1,n//10))))
