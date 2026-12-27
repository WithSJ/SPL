import sys
g=open(sys.argv[1]).read().split("\n")[:-1]
for i in range(len(g[0])): print("".join(l[i] for l in g))
