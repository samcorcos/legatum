#!/bin/bash
# shard.sh NAME POSITIONS ARMS: four one-core shards of the built harness, in parallel
cd /home/sam/.t3/worktrees/legatum/t3-f1d4143a-5a6bbc0076ade449/crates/wasm
B=$(ls -t ../../target/release/deps/zz_hold-* | grep -v '\.d$' | head -1); D=~/scratch-4919
for i in 0 1 2 3; do
 P=$(tr ',' '\n' <<<"$2" | awk -v i=$i 'NF && (NR-1)%4==i' | paste -sd,)
 [ -z "$P" ] && continue
 ~/.local/bin/legatum-run --cores 1 --local env RAYON_NUM_THREADS=1 HOLD_N=1 HOLD_POS="$P" HOLD_ARMS="$3" $B --ignored --nocapture > $D/$1.$i.log 2>&1 &
done; wait
cat $D/$1.[0-3].log > $D/$1.log; grep "test result\|panicked" $D/$1.log
