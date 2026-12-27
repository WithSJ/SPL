import sys
rows=[l.split(",") for l in open(sys.argv[1]).read().split("\n")[1:-1]]
print("%.2f"%(sum(int(r[1]) for r in rows)/len(rows)))
m=max(int(r[2]) for r in rows);print(next(r[0] for r in rows if int(r[2])==m))
