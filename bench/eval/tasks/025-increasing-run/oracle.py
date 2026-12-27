import sys
lines=open(sys.argv[1]).read().split("\n")[:-1]
v=[int(l) for l in lines];b=c=1
for i in range(1,len(v)):
    c=c+1 if v[i]>v[i-1] else 1; b=max(b,c)
print(b)
