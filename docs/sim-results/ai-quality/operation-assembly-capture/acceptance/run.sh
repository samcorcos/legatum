#!/bin/bash
# Reproduce the paired acceptance run (#472). Usage: run.sh OUT_DIR FIRST_BATCH LAST_BATCH
# Batches 0-1: both arms on every seed (full pairs). Batches 2 and up: the gene-off game on every
# seed, the gene-on game only where the gene-off game offered the capture (the gene cannot act
# anywhere else; the full pairs check that). Each batch is 50 seeds per block.
set -euo pipefail
OUT=$1; FIRST=$2; LAST=$3
B=${RUSH_LADDER:-target/release/examples/rush_ladder}
COMMON="--mode duel --players 6 --turns 700 --all 1 --assembly-trace 1"
mkdir -p "$OUT"
for b in $(seq "$FIRST" "$LAST"); do
  for block in "public 4720001" "heldout 14720001"; do
    set -- $block
    first=$(($2 + 50 * b))
    if [ "$b" -le 1 ]; then
      "$B" --arm baseline:operation_assembly_capture=0 --arm candidate:operation_assembly_capture=1 \
        --games 50 --seed $first $COMMON --out "$OUT/$1.jsonl"
      continue
    fi
    "$B" --arm baseline:operation_assembly_capture=0 --games 50 --seed $first $COMMON --out "$OUT/$1.jsonl"
    for s in $(python3 - "$OUT/$1.jsonl" $first <<'PY'
import json, sys
first = int(sys.argv[2])
for line in open(sys.argv[1]):
    r = json.loads(line)
    if r["arm"] == "baseline" and first <= r["seed"] < first + 50 and r["assembly_capture"]["stages"][7]:
        print(r["seed"])
PY
); do
      "$B" --arm candidate:operation_assembly_capture=1 --games 1 --seed $s $COMMON --out "$OUT/$1.jsonl"
    done
  done
done
