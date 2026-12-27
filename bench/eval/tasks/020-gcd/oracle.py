import sys
lines=open(sys.argv[1]).read().split("\n")[:-1]
import math
for l in lines: a,b=map(int,l.split()); print(math.gcd(a,b))
