import random,sys
r=random.Random(int(sys.argv[2]));n=int(sys.argv[1])
def b(k):
    if k==0: return ""
    i=r.randint(0,k-1); return "("+b(i)+")"+b(k-1-i)
print("\n".join(b(r.randint(0,20)) for _ in range(n)))
