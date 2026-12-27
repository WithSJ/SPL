import random,sys
r=random.Random(int(sys.argv[2]));n=int(sys.argv[1])
print("\n".join("".join(r.choice("abcdef") for _ in range(r.randint(1,6)))+" "+str(r.randint(-50,50)) for _ in range(n)))
