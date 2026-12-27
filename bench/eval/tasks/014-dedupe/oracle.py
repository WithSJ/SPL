import sys
lines=open(sys.argv[1]).read().split("\n")[:-1]
seen=set()
for l in lines:
    if l not in seen: seen.add(l); print(l)
