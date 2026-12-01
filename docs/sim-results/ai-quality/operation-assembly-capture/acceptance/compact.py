#!/usr/bin/env python3
"""Reduce rush_ladder --assembly-trace rows to the fields analyze.py reads.

compact.py BLOCK=FILE.jsonl [BLOCK=FILE.jsonl ...] | gzip -n -9 > paired-games.jsonl.gz
Rows are sorted by block, seed and arm, so the output is byte-stable. City captures are kept
only for cities some waiting operation found at 0 HP (the only ones the analysis reads).

Phase 2 of the run plays the gene-on game only where the gene-off game offered the capture.
For a seed with a gene-off row that offered nothing and no gene-on row, the gene-on row is the
gene-off row copied with "copied": true (the gene acts only on an offered capture; the
fully paired phase-1 seeds check that). A seed whose gene-on game is missing although the
gene-off game offered the capture is dropped.
"""
import json
import sys

rows = []
for spec in sys.argv[1:]:
    block, path = spec.split("=", 1)
    for line in open(path):
        r = json.loads(line)
        a = r["assembly_capture"]
        targets = {z[2] for z in a["zero_hp"]}
        out = {"block": block}
        out.update({k: r[k] for k in ["seed", "arm", "finished", "end_turn", "winners", "mismatches"]})
        out.update({k: a[k] for k in ["stages", "attacking", "zero_hp", "standings", "factions", "target_owner_end"]})
        out["captures"] = [c for c in a["captures"] if c[1] in targets]
        rows.append(out)
have = {(r["block"], r["seed"], r["arm"]) for r in rows}
for r in list(rows):
    if r["arm"] != "baseline" or (r["block"], r["seed"], "candidate") in have:
        continue
    if r["stages"][7]:
        rows.remove(r)
        continue
    c = dict(r, arm="candidate", copied=True)
    rows.append(c)
rows.sort(key=lambda r: (r["block"], r["seed"], r["arm"]))
for r in rows:
    print(json.dumps(r, sort_keys=True, separators=(",", ":")))
