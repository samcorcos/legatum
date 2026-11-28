#!/usr/bin/env python3
"""Recompute paired outcomes, uncertainty and mechanic-use totals from the committed extracts."""
import argparse, collections, gzip, json, math, pathlib, random

def read(path):
    with gzip.open(path, 'rt') as f: return json.load(f)
def wilson(w, n):
    if not n: return None
    z=1.959963984540054; p=w/n; den=1+z*z/n
    mid=(p+z*z/(2*n))/den; rad=z*math.sqrt(p*(1-p)/n+z*z/(4*n*n))/den
    return [round(100*(mid-rad),2), round(100*(mid+rad),2)]
def row(g, faction='Poland'):
    return next((p for p in g['players'] if p['faction']==faction), None)
def win(g, faction='Poland'): return int(faction in g['winner_factions'])
def valid(g): return g['outcome'] not in ['panic', 'stalled'] and not g.get('panic')
def summarize(report):
    good=[g for g in report['games'] if valid(g)]
    result={}
    for faction in sorted({p['faction'] for g in good for p in g['players']}):
        seats=[g for g in good if row(g,faction)]; w=sum(win(g,faction) for g in seats); n=len(seats)
        result[faction]={'wins':w,'appearances':n,'win_percent':round(w/n*100,2) if n else None,'wilson_95_percent':wilson(w,n)}
    metrics=collections.Counter(); incidence=collections.Counter()
    for g in good:
        for c in g.get('poland',{}).values():
            for key,value in c.items():
                if key!='first_muster_turn' and value is not None:
                    metrics[key]+=value; incidence[key]+=int(value>0)
    return {'attempted':len(report['games']),'completed':len(good),'excluded_seeds':[g['seed'] for g in report['games'] if not valid(g)],'factions':result,'poland_metric_totals':dict(metrics),'poland_seats_with_nonzero_metric':dict(incidence)}
def paired(base, arm):
    b={g['seed']:g for g in base['games']}; a={g['seed']:g for g in arm['games']}
    usable=[s for s in sorted(b.keys()&a.keys(),key=int) if valid(b[s]) and valid(a[s])]
    selected=[s for s in usable if row(b[s])]
    assert all(row(a[s]) is not None for s in selected)
    diffs=[win(a[s])-win(b[s]) for s in selected]; n=len(diffs)
    rng=random.Random(460); boot=sorted(sum(rng.choice(diffs) for _ in diffs)/n*100 for _ in range(10000)) if n else []
    gains=diffs.count(1); losses=diffs.count(-1); discord=gains+losses
    exact=min(1,2*sum(math.comb(discord,k) for k in range(min(gains,losses)+1))/2**discord) if discord else 1
    return {'completed_pairs':len(usable),'poland_pairs':n,'excluded_seeds':sorted((b.keys()|a.keys())-set(usable),key=int), 'baseline_wins':sum(win(b[s]) for s in selected),'arm_wins':sum(win(a[s]) for s in selected),'arm_minus_baseline_pp':round(sum(diffs)/n*100,2) if n else None,'paired_bootstrap_95_pp':[round(boot[249],2),round(boot[9749],2)] if boot else None,'gains':gains,'losses':losses,'mcnemar_exact_p':exact}
if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('directory',type=pathlib.Path);p.add_argument('--output',type=pathlib.Path);args=p.parse_args()
    reports={f.name.removesuffix('.json.gz'):read(f) for f in sorted(args.directory.glob('*.json.gz'))}
    out={'method':'Wins per faction appearance; paired only when both games complete. Wilson marginal intervals; seeded paired bootstrap (10000 resamples) and exact McNemar diagnostic, unadjusted for multiple comparisons. AI-only screening, not a human balance verdict.','runs':{k:summarize(v) for k,v in reports.items()}}
    if 'baseline' in reports: out['ablations']={k:paired(reports['baseline'],v) for k,v in reports.items() if k.startswith('poland_')}
    if 'historical-before' in reports and 'historical-after' in reports: out['historical_pair']=paired(reports['historical-before'],reports['historical-after'])
    text=json.dumps(out,indent=2)+'\n'
    if args.output: args.output.write_text(text)
    else: print(text,end='')
