import sys
lines=open(sys.argv[1]).read().split("\n")[:-1]
rows=[list(map(int,l.split())) for l in lines]
print(' '.join(str(max(col)) for col in zip(*rows)))
