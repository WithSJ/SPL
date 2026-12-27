import random,sys
r=random.Random(int(sys.argv[2]));n=int(sys.argv[1])
print("\n".join("k"+str(r.randint(0,99))+"="+"".join(r.choice("xyz=01") for _ in range(r.randint(0,6))) for _ in range(n)))
