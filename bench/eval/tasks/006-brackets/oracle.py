import sys
for l in open(sys.argv[1]).read().split("\n")[:-1]:
    s=[];ok=True
    for c in l:
        if c in "([{": s.append(c)
        elif not s or "([{"[")]}".index(c)]!=s.pop(): ok=False;break
    print("yes" if ok and not s else "no")
