#!/usr/bin/env python3
"""Local paired Poland audit; no cloud jobs. Run from repository root."""
import argparse, gzip, hashlib, json, pathlib, subprocess
p = argparse.ArgumentParser()
p.add_argument('--out', type=pathlib.Path, required=True)
p.add_argument('--binary', type=pathlib.Path, default=pathlib.Path('target/release/legatum-sim'))
p.add_argument('--games', type=int, default=96)
p.add_argument('--seed', type=int, default=48212826)
p.add_argument('--threads', type=int, default=12)
a = p.parse_args()
a.out.mkdir(parents=True, exist_ok=True)
revision = subprocess.check_output(['git', 'rev-parse', 'HEAD'], text=True).strip()
sha = hashlib.sha256(a.binary.read_bytes()).hexdigest()
arms = ['baseline', 'poland_grain_trade', 'poland_field_cavalry', 'poland_hussar', 'poland_cloth_hall', 'poland_retinues', 'poland_goal']
for arm in arms:
    dest = a.out / arm
    dest.mkdir(exist_ok=True)
    cmd = [str(a.binary.resolve()), '--games', str(a.games), '--seed', str(a.seed), '--players', '8', '--difficulty', 'hard', '--brain', 'scripted', '--threads', str(a.threads), '--all-factions', '--label', arm, '--out-dir', str(dest), '--status-file', str(a.out/'status.json')]
    if arm != 'baseline': cmd += ['--rule-off', arm]
    print('START', arm, flush=True)
    with (dest/'run.log').open('w') as log:
        subprocess.run(['tools/sim/slot.sh', '--threads', str(a.threads), '--', *cmd], stdout=log, stderr=subprocess.STDOUT, check=True)
    raw = next(f for f in dest.glob('*.json') if 'games' in json.loads(f.read_text()))
    report = json.loads(raw.read_text())
    # Keep every game's outcomes/players and Poland observer, omit unrelated bulky telemetry.
    games = []
    for g in report['games']:
        row = {k: v for k, v in g.items() if k not in ('telemetry', 'wonder_stats')}
        row['poland'] = (g.get('telemetry') or {}).get('poland', {})
        games.append(row)
    result = {'revision': revision, 'binary_sha256': sha, 'raw_sha256': hashlib.sha256(raw.read_bytes()).hexdigest(), 'projection': 'All game fields except telemetry/wonder_stats; poland is telemetry.poland. No game excluded.', 'meta': report['meta'], 'games': games}
    with gzip.open(a.out/f'{arm}.json.gz', 'wt') as f: json.dump(result, f, separators=(',', ':'))
    print('DONE', arm, flush=True)
