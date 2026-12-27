import sys
lines=open(sys.argv[1]).read().split("\n")[:-1]
import heapq
from collections import defaultdict
ind=defaultdict(int);nx=defaultdict(set);ns=set()
for l in lines:
    a,b=l.split();ns|={a,b}
    if b not in nx[a]: nx[a].add(b);ind[b]+=1
h=[x for x in ns if ind[x]==0];heapq.heapify(h);out=[]
while h:
    x=heapq.heappop(h);out.append(x)
    for y in nx[x]:
        ind[y]-=1
        if ind[y]==0: heapq.heappush(h,y)
print('\n'.join(out) if len(out)==len(ns) else 'cycle')
