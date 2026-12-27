import random,sys
r=random.Random(int(sys.argv[2]));n=int(sys.argv[1])
base=["".join(r.choice("abcde") for _ in range(r.randint(1,5))) for _ in range(max(1,n//4))]
out=[]
for _ in range(n):
    w=list(r.choice(base)); r.shuffle(w); out.append("".join(w))
print("\n".join(out))
