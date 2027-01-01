import re,collections,math,os
D=os.path.expanduser('~/scratch-4919/')
R={}
for x in open(D+'rules.log'):
    m=re.search(r'RULE (\S+) (\w+) (\S+) (\d) took=(\d+) lost=(\d+) own=(\d+) razed=(\d+) cities=(\d+) army=(-?\d+) relief=(\d+) refused=(.*)',x)
    if m:R[(m[1],m[2],m[3],int(m[4]))]=list(map(int,m.groups()[4:11]))
pairs=sorted({k[:2] for k in R});print('empires',len(pairs),'runs',len(R))
names=['took','lost','own lost','razed','cities','army']
for a in('C','R','R?','N'):
    t=[sum(R[(*p,a,s)][i] for p in pairs for s in range(3)) for i in range(6)]
    print(a,dict(zip(names,t)))
for a in('R','R?','N'):
    for i in(1,2,4):
        d=[sum(R[(*p,a,s)][i]-R[(*p,'C',s)][i] for s in range(3)) for p in pairs]
        print(a,names[i],'change',sum(d),'better/worse/same by empire',sum(x<0 for x in d),sum(x>0 for x in d),sum(x==0 for x in d))
print('German war');[print(k,v) for k,v in R.items() if k[0]=='air-germany-surge' and k[1]=='Germany']
print('by seed (captures, losses, cities)')
for a in('C','R','R?','N'):print(a,[tuple(sum(R[(*p,a,s)][i] for p in pairs) for i in(0,1,4)) for s in range(3)])
# clustered by position: resample positions
import random
random.seed(1);pos=sorted({p[0] for p in pairs})
for a in('R','R?','N'):
    for i in(1,4):
        d={q:sum(R[(*p,a,s)][i]-R[(*p,'C',s)][i] for p in pairs if p[0]==q for s in range(3)) for q in pos}
        b=sorted(sum(d[random.choice(pos)] for _ in pos) for _ in range(4000))
        print(a,names[i],sum(d.values()),'95% by position',b[100],b[3899])
