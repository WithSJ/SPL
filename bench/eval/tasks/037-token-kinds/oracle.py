import sys
lines=open(sys.argv[1]).read().split("\n")[:-1]
import re
t=[x for l in lines for x in l.split(' ') if x]
nu=sum(1 for x in t if re.fullmatch('[0-9]+',x));wo=sum(1 for x in t if re.fullmatch('[a-zA-Z]+',x))
print(f'numbers {nu} words {wo} other {len(t)-nu-wo}')
