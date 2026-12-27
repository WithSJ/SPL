import sys
lines=open(sys.argv[1]).read().split("\n")[:-1]
for l in lines:
    d=m=0
    for c in l: d+=1 if c=='(' else -1; m=max(m,d)
    print(m)
