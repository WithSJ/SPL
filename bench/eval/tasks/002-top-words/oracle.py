import sys,collections
c=collections.Counter(open(sys.argv[1]).read().split())
for w,k in sorted(c.items(),key=lambda x:(-x[1],x[0]))[:3]: print(w,k)
