import sys
lines=open(sys.argv[1]).read().split("\n")[:-1]
def sh(c,k):
    for b in ('a','A'):
        o=ord(b)
        if o<=ord(c)<o+26: return chr((ord(c)-o+k)%26+o)
    return c
for l in lines:
    k,s=l.split(' ',1); print(''.join(sh(c,int(k)) for c in s))
