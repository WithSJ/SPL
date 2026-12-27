import random,sys
r=random.Random(int(sys.argv[2]));n=int(sys.argv[1])
import datetime
b=datetime.date(1900,1,1);out=[]
for _ in range(n):
    a=b+datetime.timedelta(r.randint(0,73000));c=b+datetime.timedelta(r.randint(0,73000)); out.append(f"{a} {c}")
print("\n".join(out))
