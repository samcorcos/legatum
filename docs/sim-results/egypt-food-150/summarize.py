#!/usr/bin/env python3
"""Extract paired Egypt outcomes and common-turn expansion from two simulator reports."""
import json
import statistics
import sys
from pathlib import Path

arms = [json.loads(Path(p).read_text()) for p in sys.argv[1:]]
assert len(arms) == 2, 'pass the 150% and 200% reports, in that order'
for expected, arm in zip([150, 200], arms):
    assert f'egypt-nile-food={expected}' in arm['meta']['command']
    assert arm['summary']['panics'] == 0
    assert arm['meta']['safety_cap'] == 1200
    assert arm['meta']['turn_limit'] is None
maps = [{g['seed']: g for g in arm['games']} for arm in arms]
assert maps[0].keys() == maps[1].keys() and len(maps[0]) == 8
rows = []
for seed in sorted(maps[0], key=int):
    games = [arm[seed] for arm in maps]
    assert [p['faction'] for p in games[0]['players']] == [p['faction'] for p in games[1]['players']]
    players = [next(p for p in g['players'] if p['faction'] == 'Egypt') for g in games]
    assert players[0]['id'] == players[1]['id']
    assert all(p['difficulty'] == 'Hard' for g in games for p in g['players'])
    assert all(g['turns'] >= 100 for g in games), 'common-turn comparison requires T100 observations'
    rows.append({'seed': seed, 'egypt_seat': players[0]['id'], 'arms': [
        {'food_percent': percent, 'outcome': g['outcome'], 'turns': g['turns'],
         'winner_factions': g['winner_factions'], 'egypt_won': p['won'], 'egypt_alive': p['alive'],
         'cities_at_turns': p['cities_at_turns'], 'vp_at_100': g['team_vp_turn_100'][str(p['team'])]}
        for percent, g, p in zip([150, 200], games, players)]})
summary = {'pairs': len(rows), 'cap': 1200, 'rows': rows, 'common_turn_cities': {}}
for turn in [25, 50, 75, 100]:
    values = [[r['arms'][i]['cities_at_turns'][str(turn)] for r in rows] for i in [0, 1]]
    summary['common_turn_cities'][str(turn)] = {
        'mean_150': statistics.mean(values[0]), 'mean_200': statistics.mean(values[1]),
        'paired_mean_150_minus_200': statistics.mean(a - b for a, b in zip(*values))}
summary['wins'] = [sum(r['arms'][i]['egypt_won'] for r in rows) for i in [0, 1]]
summary['stalled'] = [sum(r['arms'][i]['outcome'] == 'stalled' for r in rows) for i in [0, 1]]
summary['vp_at_100_means'] = [statistics.mean(r['arms'][i]['vp_at_100'] for r in rows) for i in [0, 1]]
print(json.dumps(summary, indent=2) + '\n', end='')
