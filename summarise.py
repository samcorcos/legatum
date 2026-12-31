import re,sys,collections
T=collections.OrderedDict(); pos=None; per={}; W={}
for l in open(sys.argv[1],errors='replace'):
    if l.startswith('RUNSTART'): _,pos,arm=l.split()[:3]
    m=re.match(r'NOPLAN members=(\d+) why=(\w+)',l)
    if m: W.setdefault(arm,collections.Counter())[m[2]]+=1
    if l.startswith('RESULT'):
        g=lambda k:re.search(r'\b'+k+r'=(\S+)',l)[1]
        c=T.setdefault(g('arm'),collections.Counter())
        stop=re.search(r'"No safe[^"]*": (\d+)',l)
        row=dict(n=1,taken=int(g('taken')),uniq=int(g('uniq')),heldnamed=int(g('heldnamed')),net=int(g('cities'))-int(g('own0')),lost=len(re.findall('@',re.search(r'lostcities=(\[.*?\])',l)[1])),units=int(g('unitslost')),dec=int(g('decisions')),asks=int(g('asks')),met=g('met')!='None',nearidle=int(g('nearidle')),field=int(g('field')),back=int(g('back')),nosafe=int(stop[1]) if stop else 0)
        for k,v in row.items(): c[k]+=v
        per.setdefault(pos,{})[g('arm')]=row
for a,c in T.items(): print(a.ljust(14),dict(c))
print(W)
print('unique named / net cities / units lost')
for p,d in per.items(): print(p.ljust(30),*[f"{d[a]['uniq']}/{d[a]['net']:+d}/{d[a]['units']}".ljust(12) for a in T if a in d])
