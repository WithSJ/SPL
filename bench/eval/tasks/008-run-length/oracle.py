import sys,itertools
for l in open(sys.argv[1]).read().split("\n")[:-1]: print("".join(k+str(len(list(g))) for k,g in itertools.groupby(l)))
