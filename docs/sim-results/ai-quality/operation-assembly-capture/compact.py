#!/usr/bin/env python3
"""Reduce rush_ladder --assembly-trace rows to the fields analyze.py reads.

compact.py BLOCK=FILE.jsonl [BLOCK=FILE.jsonl ...] > paired-games.jsonl
Rows are sorted by block, seed and arm, so the output is byte-stable.
"""
import json
import sys

KEEP = ["seed", "arm", "seat", "faction", "won", "finished", "end_turn", "winners"]
rows = []
for spec in sys.argv[1:]:
    block, path = spec.split("=", 1)
    for line in open(path):
        r = json.loads(line)
        out = {"block": block}
        out.update({k: r[k] for k in KEEP})
        out.update(r["assembly_capture"])
        rows.append(out)
rows.sort(key=lambda r: (r["block"], r["seed"], r["arm"]))
for r in rows:
    print(json.dumps(r, sort_keys=True, separators=(",", ":")))
