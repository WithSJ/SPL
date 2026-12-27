import sys
lines=open(sys.argv[1]).read().split("\n")[:-1]
for l in lines:
    s=set();o='-'
    for c in l:
        if c in s: o=c;break
        s.add(c)
    print(o)
