import random,sys
r=random.Random(int(sys.argv[2]));n=int(sys.argv[1])
t=r.randint(-50,50)
print(t);print("\n".join(str(r.randint(-60,60)) for _ in range(n)))
