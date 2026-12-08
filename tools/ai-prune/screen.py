#!/usr/bin/env python3
"""Class C screen for the AI simplification campaign (#961).

Each arm is a sparse AI parameter file that switches one rule off. In every game half the
seats play the arm (`--opponent-params`, seat s of game i when s + i is odd) and half play
the shipped AI, over the eleven-faction census (`--all-factions --players 8`). The arm's
effect is the paired difference between the two halves of the same games.

  screen.py run  --binary SIM --arms arms.json --games 1232 --seed 70001 --jobs 16 --out DIR
  screen.py report --out DIR

arms.json: {"arms": [{"label": "decisive_buy", "params": {...}, "factions": ["Rome"]?}]}
`factions` (optional) marks a faction rule (one seat of that faction per game at most): every seat
runs the arm and the report pairs that faction's result game by game with a shared baseline run
on the same seeds (added automatically).
The report gives, per arm, the per-seat win-rate difference (arm minus shipped, in points)
with a 95% interval, and the VP-share difference.
"""
import argparse, json, math, os, subprocess, sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

BASELINE = '_baseline'
# Shipped Hard wraps the scripted brain in SearchBrain(experimental_full) (wasm session
# make_brain). Parameterized seats get plain scripted Hard unless --search is given, so every
# run passes this spec: with it an empty parameter file plays the shipped game exactly.
SHIPPED_HARD = 'k=0,jt,vf,wp'


def shard_plan(games, seed, jobs):
    if games % 88:
        sys.exit('--games must be a multiple of 88')
    blocks = games // 88
    per = [blocks // jobs + (1 if k < blocks % jobs else 0) for k in range(jobs)]
    out, start = [], 0
    for k, b in enumerate(per):
        if b:
            out.append((k, seed + start * 1000, b * 88))
            start += b
    return out


def run(args):
    arms = json.loads(Path(args.arms).read_text())['arms']
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    jobs = []
    if any(a.get('factions') for a in arms):
        arms = arms + [{'label': BASELINE, 'params': None}]
    for arm in arms:
        d = out / arm['label']
        d.mkdir(exist_ok=True)
        pf = d / 'params.json'
        (d / 'arm.json').write_text(json.dumps(arm))
        if arm['params'] is None:
            flag = []
        else:
            flag = ['--ai-params' if arm.get('factions') else '--opponent-params', str(pf)]
        params = dict(arm['params'] or {})
        params.setdefault('schema', 1)
        params.setdefault('name', arm['label'])
        params.setdefault('decisions_mode', 'explicit')
        pf.write_text(json.dumps(params))
        for k, s, g in shard_plan(args.games, args.seed, args.shards):
            sd = d / f'shard-{k}'
            if (sd / 'done').exists():
                continue
            sd.mkdir(exist_ok=True)
            cmd = [args.binary, '--players', '8', '--all-factions', '--difficulty', 'hard',
                   '--games', str(g), '--seed', str(s), '--search', SHIPPED_HARD, *flag, '--threads', str(args.threads), '--out-dir', str(sd), '--label', 'screen']
            jobs.append((cmd, sd))

    def go(job):
        cmd, sd = job
        with open(sd / 'sim.log', 'w') as log:
            r = subprocess.run(cmd, stdout=log, stderr=subprocess.STDOUT)
        if r.returncode == 0:
            (sd / 'done').write_text('ok')
        return r.returncode

    with ThreadPoolExecutor(args.jobs) as ex:
        codes = list(ex.map(go, jobs))
    bad = sum(1 for c in codes if c)
    print(f'{len(jobs)} shards run, {bad} failed')
    return 1 if bad else 0


def games_of(armdir, keyed=False):
    for f in sorted(armdir.glob('shard-*/*.json')):
        data = json.loads(f.read_text())
        if isinstance(data, dict) and 'games' in data:
            for i, g in enumerate(data['games']):
                yield ((f.parent.name, g.get('index', i)), g) if keyed else g


def faction_arm(label, games, baseline, only):
    """A faction rule: every seat runs the arm (--ai-params; the rule only acts for its
    faction), paired game by game with the shared baseline run on the same seeds. The
    difference is that faction's win share (and VP share) in each game where it plays."""
    diffs, vps = [], []
    for key, g in games:
        b = baseline.get(key)
        if b is None:
            continue
        def share(run):
            winners = set(run.get('winner_players') or [])
            tot = sum(p.get('vp', 0) for p in run['players'])
            w = v = 0.0
            seen = False
            for p in run['players']:
                if p['faction'] in only:
                    seen = True
                    w += (1.0 / len(winners)) if p['id'] in winners else 0.0
                    v += p.get('vp', 0) / max(1, tot) * len(run['players'])
            return seen, w, v
        seen, wa, va = share(g)
        _, wb, vb = share(b)
        if seen:
            diffs.append(wa - wb)
            vps.append(va - vb)
    n = len(diffs)
    if not n:
        return None
    mean = sum(diffs) / n
    sd = math.sqrt(sum((x - mean) ** 2 for x in diffs) / max(1, n - 1))
    half = 1.96 * sd / math.sqrt(n)
    return (label, n, 100 * mean, 100 * (mean - half), 100 * (mean + half), 100 * sum(vps) / n)


def report(args):
    rows = []
    for armdir in sorted(Path(args.out).iterdir()):
        if not (armdir / 'arm.json').exists() or armdir.name == BASELINE:
            continue
        arm = json.loads((armdir / 'arm.json').read_text())
        only = set(arm.get('factions') or [])
        if only:
            baseline = dict(games_of(Path(args.out) / BASELINE, keyed=True))
            row = faction_arm(arm['label'], games_of(armdir, keyed=True), baseline, only)
            if row:
                rows.append(row)
            continue
        diffs, vps, n = [], [], 0
        for i, g in enumerate(games_of(armdir)):
            idx = g['index']
            winners = set(g.get('winner_players') or [])
            cand_pts = ctl_pts = 0.0
            cand_vp = ctl_vp = tot_vp = 0
            seats = {True: 0, False: 0}
            for p in g['players']:
                arm_seat = (p['id'] + idx) % 2 == 1  # --opponent-params seats
                pts = (1.0 / len(winners)) if p['id'] in winners else 0.0
                tot_vp += p.get('vp', 0)
                seats[arm_seat] += 1
                if arm_seat:
                    cand_pts += pts; cand_vp += p.get('vp', 0)
                else:
                    ctl_pts += pts; ctl_vp += p.get('vp', 0)
            if not seats[True] or not seats[False]:
                continue
            n += 1
            diffs.append(cand_pts / seats[True] - ctl_pts / seats[False])
            vps.append((cand_vp / seats[True] - ctl_vp / seats[False]) / max(1, tot_vp) * (seats[True] + seats[False]))
        if not n:
            continue
        mean = sum(diffs) / n
        sd = math.sqrt(sum((x - mean) ** 2 for x in diffs) / max(1, n - 1))
        half = 1.96 * sd / math.sqrt(n)
        vmean = sum(vps) / n
        rows.append((arm['label'], n, 100 * mean, 100 * (mean - half), 100 * (mean + half), 100 * vmean))
    print('| arm | games | per-seat win diff (pts) | 95% interval | VP-share diff (pts) | screen |')
    print('|---|---:|---:|---|---:|---|')
    for label, n, m, lo, hi, v in rows:
        verdict = 'remove candidate' if lo > -1.0 and v >= -0.5 else 'keep'
        print(f'| {label} | {n} | {m:+.2f} | [{lo:+.2f}, {hi:+.2f}] | {v:+.2f} | {verdict} |')


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest='cmd', required=True)
    r = sub.add_parser('run')
    r.add_argument('--binary', required=True)
    r.add_argument('--arms', required=True)
    r.add_argument('--games', type=int, default=1232)
    r.add_argument('--seed', type=int, default=70001)
    r.add_argument('--shards', type=int, default=4, help='shards per arm')
    r.add_argument('--jobs', type=int, default=os.cpu_count() // 4 or 1)
    r.add_argument('--threads', type=int, default=4)
    r.add_argument('--out', required=True)
    p = sub.add_parser('report')
    p.add_argument('--out', required=True)
    a = ap.parse_args()
    sys.exit(run(a) if a.cmd == 'run' else report(a))


if __name__ == '__main__':
    main()
