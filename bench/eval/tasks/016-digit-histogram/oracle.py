import sys
lines=open(sys.argv[1]).read().split("\n")[:-1]
for d in range(10): print(f'{d}: {sum(1 for l in lines if l==str(d))}')
