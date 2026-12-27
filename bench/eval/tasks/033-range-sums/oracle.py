import sys
lines=open(sys.argv[1]).read().split("\n")[:-1]
v=list(map(int,lines[0].split()));p=[0]
for x in v: p.append(p[-1]+x)
for l in lines[1:]: a,b=map(int,l.split()); print(p[b+1]-p[a])
