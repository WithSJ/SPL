import sys
lines=open(sys.argv[1]).read().split("\n")[:-1]
for l in lines: print(bin(int(l))[2:])
