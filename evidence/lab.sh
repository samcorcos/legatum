#!/bin/bash
# lab.sh NAME "OPTS": battles, grids and Allahabad; one remote job for each option set, in parallel
cd REPO
for o in $2; do
legatum-run --anywhere bash -c "export WG_OPT=$o; echo OPT $o; cargo test --release -p legatum-sim --example combat_lab war_goal -- --include-ignored --nocapture --test-threads=1; cargo test --release -p legatum-ai --test city_objective; true" > DIR/$1.$o.log 2>&1 &
done; wait
for o in $2; do grep -hE "^error\[|^error: could" -A9 DIR/$1.$o.log | head -20; grep -hE "^OPT|BATTLE|GRID|a_war_goal|MoveUnit" DIR/$1.$o.log | sed 's/test war_goal_gate::war_goal_[a-z_]* ... //' | cut -c1-230; done
