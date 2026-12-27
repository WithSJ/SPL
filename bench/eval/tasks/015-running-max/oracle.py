import sys
lines=open(sys.argv[1]).read().split("\n")[:-1]
m=None
for l in lines:
    x=int(l); m=x if m is None or x>m else m; print(m)
