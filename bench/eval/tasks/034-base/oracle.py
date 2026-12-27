import sys
lines=open(sys.argv[1]).read().split("\n")[:-1]
D='0123456789abcdefghijklmnopqrstuvwxyz'
for l in lines:
    b,x=map(int,l.split());s=''
    while x: s=D[x%b]+s;x//=b
    print(s or '0')
