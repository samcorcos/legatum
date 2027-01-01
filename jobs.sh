#!/bin/bash
# jobs.sh NAME: run the job lines in NAME.jobs in four even one-core shards
cd /home/sam/.t3/worktrees/legatum/t3-f1d4143a-5a6bbc0076ade449/crates/wasm
B=$(ls -t ../../target/release/deps/zz_hold-* | grep -v '\.d$' | head -1); D=~/scratch-4919
shuf --random-source=<(yes) $D/$1.jobs > $D/$1.mix
for i in 0 1 2 3; do awk -v i=$i 'NR%4==i' $D/$1.mix > $D/$1.$i.jobs
 ~/.local/bin/legatum-run --cores 1 --local env RAYON_NUM_THREADS=1 HOLD_N=1 HOLD_JOBS=$D/$1.$i.jobs $B jobs --exact --ignored --nocapture > $D/$1.$i.log 2>&1 &
done; wait; cat $D/$1.[0-3].log > $D/$1.log; grep "test result\|panicked" $D/$1.log
