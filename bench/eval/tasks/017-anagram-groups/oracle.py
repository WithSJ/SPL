import sys
lines=open(sys.argv[1]).read().split("\n")[:-1]
print(len({''.join(sorted(l)) for l in lines}))
