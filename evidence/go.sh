#!/bin/bash
# go.sh NAME SET ARMS "SEEDS" [s.py flag]: one remote job for each seed, in parallel
cd REPO
for s in $4; do
legatum-run --anywhere env WG_SET=$2 WG_ARMS=$3 WG_SEED=$s cargo test --release -p legatum-wasm --test zz_test_a -- --ignored --nocapture > DIR/$1.$s.log 2>&1 &
done; wait
cat DIR/$1.[0-9].log > DIR/$1.log
grep -E "^error" -A9 DIR/$1.log | head -40; grep "test result" DIR/$1.log; python3 DIR/s.py DIR/$1.log $5
