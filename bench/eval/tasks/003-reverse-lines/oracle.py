import sys
for l in open(sys.argv[1]).read().split("\n")[:-1]: print(l[::-1])
