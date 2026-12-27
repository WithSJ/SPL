import sys
lines=open(sys.argv[1]).read().split("\n")[:-1]
rows=[(l.split()[0],int(l.split()[1]),l) for l in lines]
for _,_,l in sorted(rows,key=lambda x:(-x[1],x[0])): print(l)
