import sys
lines=open(sys.argv[1]).read().split("\n")[:-1]
from collections import deque
g=lines;h=len(g);w=len(g[0])
s=next((y,x) for y in range(h) for x in range(w) if g[y][x]=='S')
d={s:0};q=deque([s]);ans=-1
while q:
    a,b=q.popleft()
    if g[a][b]=='E': ans=d[(a,b)];break
    for p,qq in((a+1,b),(a-1,b),(a,b+1),(a,b-1)):
        if 0<=p<h and 0<=qq<w and g[p][qq]!='#' and (p,qq) not in d: d[(p,qq)]=d[(a,b)]+1;q.append((p,qq))
print(ans)
