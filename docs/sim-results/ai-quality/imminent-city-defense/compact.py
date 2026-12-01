#!/usr/bin/env python3
"""Keep the per-game fields the analysis reads, as deterministic gzipped JSON lines.

Usage: compact.py RAW_JSONL OUT_JSONL_GZ
"""
import gzip
import json
import sys

FIELDS = ('arm', 'seed', 'seat', 'faction', 'finished', 'won', 'winners', 'end_turn', 'alive',
          'lost', 'first_lost', 'captured', 'capital_lost', 'cities_end', 'vp', 'vp_share',
          'mismatches', 'late_city_assaults')
rows = [json.loads(line) for line in open(sys.argv[1]) if line.strip()]
rows.sort(key=lambda r: (r['seed'], r['arm']))
body = ''.join(json.dumps({k: r[k] for k in FIELDS}, separators=(',', ':'), sort_keys=True) + '\n'
               for r in rows)
with open(sys.argv[2], 'wb') as out, gzip.GzipFile(fileobj=out, mode='wb', mtime=0, filename='') as gz:
    gz.write(body.encode())
