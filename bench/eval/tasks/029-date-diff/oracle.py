import sys
lines=open(sys.argv[1]).read().split("\n")[:-1]
import datetime
for l in lines:
    a,b=(datetime.date.fromisoformat(x) for x in l.split()); print(abs((a-b).days))
