import sys
lines=open(sys.argv[1]).read().split("\n")[:-1]
for l in lines:
    v=sorted(map(int,l.split()));k=len(v)
    print(v[k//2] if k%2 else (v[k//2-1]+v[k//2])//2)
