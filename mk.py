import re,os
D=os.path.expanduser('~/scratch-4919/');T=open(D+'arms.log').read()
pos=None;cap=set()
for x in T.split('\n'):
    if 'POSITION ' in x[:60]:pos=x.split('POSITION ')[1]
    m=re.match(r'  TAKE .* by (\w+) T',x)or re.match(r'  LOSS .*holder=(\w+)',x)
    if m and m[1]!='Barbarians':cap.add((pos,m[1]))
# every job again: the player id in the log needs its name, so log pairs from the job order
o=[f'rule {i} {f} {a} {s}' for i,f in sorted(cap) for a in('C','R','R?','N') for s in range(3)]
open(D+'rules.jobs','w').write('\n'.join(o)+'\n');print(len(cap),len(o))
