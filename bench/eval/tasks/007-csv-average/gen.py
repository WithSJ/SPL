import random,sys
r=random.Random(int(sys.argv[2]));n=int(sys.argv[1])
print("name,score,age");print("\n".join("p%d,%d,%d"%(i,r.randint(0,100),r.randint(1,99)) for i in range(max(1,n))))
