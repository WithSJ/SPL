import sys
lines=open(sys.argv[1]).read().split("\n")[:-1]
g=lines;h=len(g);w=len(g[0]);seen=set();c=0
for y in range(h):
    for x in range(w):
        if g[y][x]=='#' and (y,x) not in seen:
            c+=1;st=[(y,x)];seen.add((y,x))
            while st:
                a,b=st.pop()
                for p,q in((a+1,b),(a-1,b),(a,b+1),(a,b-1)):
                    if 0<=p<h and 0<=q<w and g[p][q]=='#' and (p,q) not in seen: seen.add((p,q));st.append((p,q))
print(c)
