import sys
lines=open(sys.argv[1]).read().split("\n")[:-1]
for l in lines: print(max((len(x) for x in l.split(' ') if x),default=0))
