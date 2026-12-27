import sys
for l in open(sys.argv[1]).read().split("\n")[:-1]: print(sum(int(x) for x in l.split()) if l else 0)
