import sys
lines=open(sys.argv[1]).read().split("\n")[:-1]
for l in lines:
    x=int(l);c=0
    while x!=1: x=x//2 if x%2==0 else 3*x+1;c+=1
    print(c)
