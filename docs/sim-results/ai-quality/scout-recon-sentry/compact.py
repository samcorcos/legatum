#!/usr/bin/env python3
"""Write scout_sentry rows as deterministic gzipped JSON lines, sorted by seed then arm.

Usage: compact.py RAW_JSONL OUT_JSONL_GZ
Every field the runner wrote is kept; only the order and the encoding are fixed.
"""
import gzip
import json
import sys

rows = [json.loads(line) for line in open(sys.argv[1]) if line.strip()]
rows.sort(key=lambda r: (r['seed'], r['arm']))
body = ''.join(json.dumps(r, separators=(',', ':'), sort_keys=True) + '\n' for r in rows)
with open(sys.argv[2], 'wb') as out, gzip.GzipFile(fileobj=out, mode='wb', mtime=0, filename='') as gz:
    gz.write(body.encode())
