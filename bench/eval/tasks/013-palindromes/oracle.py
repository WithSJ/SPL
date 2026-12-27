import sys
lines=open(sys.argv[1]).read().split("\n")[:-1]
print(sum(1 for l in lines if (lambda s:s==s[::-1])([c.lower() for c in l if c.isascii() and c.isalpha()])))
