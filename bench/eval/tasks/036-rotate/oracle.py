import sys
lines=open(sys.argv[1]).read().split("\n")[:-1]
for row in zip(*lines[::-1]): print(''.join(row))
