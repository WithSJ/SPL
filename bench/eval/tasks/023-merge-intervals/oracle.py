import sys
lines=open(sys.argv[1]).read().split("\n")[:-1]
iv=sorted(tuple(map(int,l.split())) for l in lines);m=[]
for a,b in iv:
    if m and a<=m[-1][1]: m[-1][1]=max(m[-1][1],b)
    else: m.append([a,b])
for a,b in m: print(a,b)
