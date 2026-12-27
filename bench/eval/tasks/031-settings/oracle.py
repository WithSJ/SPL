import sys
lines=open(sys.argv[1]).read().split("\n")[:-1]
d={}
for l in lines: k,v=l.split('=',1); d[k]=v
for k in sorted(d): print(f'{k}={d[k]}')
