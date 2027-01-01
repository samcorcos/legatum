import re,sys,collections
R=collections.defaultdict(dict);N={};loss=[]
T=open(sys.argv[1]).read().split('\n')
for x in T:
    m=re.search(r'  LOSS (\S+) (.+?) holder=(\w+) took=(\S+) lost=T(\d+)',x)
    if m: loss.append(m.groups())
    m=re.search(r'ARM (\S+) (\d+) (\d+) (\d+) (\S+) (\d) held=(\d) fell=(\S+) other=(\d+) army=(-?\d+) start=(\d+) (.*)',x)
    if m:
        i,c,p,l,a,r,h,f,o,ar,s,n=m.groups()
        R[(i,int(c),int(l))].setdefault(a,{})[int(r)]=(int(h),int(o),int(ar),f,n)
arms=['C','F','R','G','M','FRGM','C@take','S@take','D@take']
arms=list(dict.fromkeys(arms+[a for k in R.values() for a in k]))
print('%-44s'%'loss',*['%-8s'%a for a in arms])
tot=collections.Counter();cost=collections.Counter();army=collections.Counter();rep=0;reps=0;kr=collections.Counter()
for k,v in R.items():
    def h(a): return sum(x[0] for x in v[a].values()) if a in v else None
    print('%-44s'%f'{k[0]} {k[1]} T{k[2]}',*['%-8s'%('-' if h(a) is None else f'{h(a)}/3') for a in arms])
    for a in arms:
        b='C@take' if '@' in a or '^' in a else 'C'
        if h(a) is None: continue
        if h(b)<2:
            tot[a,'n']+=1;tot[a,'kept']+=h(a)>=2;kr[a]+=h(a)
            cost[a]+=sum(v[a][r][1]-v[b][r][1] for r in v[a]);army[a]+=sum(v[a][r][2]-v[b][r][2] for r in v[a])
print()
for a in arms:print(a,f"kept {tot[a,'kept']}/{tot[a,'n']} repeatable; replies {kr[a]}/{3*tot[a,'n']}; other cities {cost[a]:+d}; army {army[a]:+d}")
if len(sys.argv)>2:
    for k,v in R.items():
        for a in v:
            if a in sys.argv[2].split(','):
                for r,x in v[a].items():print(k,a,r,x[0],x[1],x[2],x[3],x[4][:420])
for x in T:
    if x.startswith('REFUSED'):print(x[:700])
