import sys
lines=open(sys.argv[1]).read().split("\n")[:-1]
from collections import Counter
c=Counter(ch.lower() for l in lines for ch in l if ch.isascii() and ch.isalpha())
for k in sorted(c): print(k,c[k])
