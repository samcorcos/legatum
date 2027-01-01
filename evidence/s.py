import re,sys,collections
G=collections.defaultdict(list);L=collections.defaultdict(list);T=collections.OrderedDict();per=collections.defaultdict(dict)
for l in open(sys.argv[1],errors='replace'):
    m=re.match(r'RESULT (\S+) arm=(\S+) seed=(\d+) (.*) bad=(\d+) (.*)',l)
    if l.startswith('HOLDOUT') and '-v' in sys.argv: print(l[:900])
    if not m: continue
    d={k:int(v) for k,v in re.findall(r'(\w+)=(\d+)',m[4])};d['bad']=int(m[5])
    if m[1].startswith('PERM') or (m[1].startswith('ITEM3') and '-g' in sys.argv): G[m[2]]+=[d['held']];L[m[2]]+=[d['lost']];continue
    if m[1].startswith('ITEM3'): print(m[1],m[2],m[3],'held',d['held'],'lost',d['lost'],'units',d['units'],l[l.index('heldnames'):].strip());continue
    c=T.setdefault(m[2],collections.Counter());c['n']+=1
    for k,v in d.items(): c[k]+=v
    p=per[m[1]].setdefault(m[2],collections.Counter())
    for k in('held','lost','units'):p[k]+=d[k]
    if d['bad'] : print('BAD',m[1],m[2],m[6][:300])
for a,c in T.items(): print(a.ljust(10),dict(c))
if '-p' in sys.argv:
    for p,d in per.items(): print(p.ljust(30),*[f"{x['held']}/{x['lost']}/{x['units']}".ljust(11) for x in (d.get(a,collections.Counter()) for a in T)])

for a in G: print('GERMANY',a,'mean held %.2f'%(sum(G[a])/len(G[a])),'share>=2 %.2f'%(sum(x>=2 for x in G[a])/len(G[a])),'lost %.2f'%(sum(L[a])/len(L[a])),len(G[a]),G[a])
