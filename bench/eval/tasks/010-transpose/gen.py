import random,sys
r=random.Random(int(sys.argv[2]));h=max(1,int(sys.argv[1])//10);w=r.randint(1,30)
print("\n".join("".join(r.choice("#.") for _ in range(w)) for _ in range(h)))
