import sys
lines=open(sys.argv[1]).read().split("\n")[:-1]
from collections import Counter
t=int(lines[0]);c=Counter(int(x) for x in lines[1:]);s=0
for x,k in c.items():
    y=t-x
    if x<y: s+=k*c.get(y,0)
    elif x==y: s+=k*(k-1)//2
print(s)
