#!/usr/bin/env python3
"""Write one legatum-sim report per arm as deterministic gzipped JSON lines, one row per game.

Usage: compact.py OFF_REPORT_JSON ON_REPORT_JSON OUT_JSONL_GZ
"""
import gzip
import json
import sys


def rows(path, arm):
    for g in json.load(open(path))['games']:
        t = g['telemetry']
        yield {
            'seed': g['seed'],
            'arm': arm,
            'turns': g['turns'],
            'outcome': g['outcome'],
            'winner_team': g['winner_team'],
            'winner_factions': g['winner_factions'],
            'city_captures': g['city_captures'],
            'eliminations': len(g['eliminations']),
            'war_starts': t['diplomacy']['war_starts'],
            'holds': [[h['team'], h['start_turn'], h['end_turn'], h['result']] for h in t['victory_holds']['holds']],
        }


out = sorted([*rows(sys.argv[1], 'off'), *rows(sys.argv[2], 'on')], key=lambda r: (r['seed'], r['arm']))
body = ''.join(json.dumps(r, separators=(',', ':'), sort_keys=True) + '\n' for r in out)
with open(sys.argv[3], 'wb') as f, gzip.GzipFile(fileobj=f, mode='wb', mtime=0, filename='') as gz:
    gz.write(body.encode())
