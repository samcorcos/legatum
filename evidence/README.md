# War goals, step 1 and Test A (#4845): evidence, not for merging

The code in this commit is the frozen trial. It failed Test A item 3, so it is not on master. The parent commit 6b757363b2 holds the design phase's evidence.

- `crates/core/src/war_goals.rs`, `crates/wasm/src/war_goals.rs`, `crates/ai/src/war_goal.rs`: the saved goal, the host's plan, and the army's orders.
- `crates/wasm/tests/zz_test_a.rs`: the 34 positions. `WG_SET=all|tune|perm`, `WG_ARMS=rival,goal34244`, `WG_SEED=0..2`.
- `crates/sim/examples/combat_lab/war_goal_gate.rs`: the seven battles, Hills and rivers.
- `crates/wasm/tests/zz_time.mjs`: browser-engine timing in Node.
- `evidence/final.txt`, `final.log`: the one full run. `time.log`: timing. `p1` to `p3`: the German war with its three cities named in six orders. `r4` to `r12`, `d13`, `d14`: the fix round.

Switches in `OPT` (add them up; frozen at 34244 = 32768+1024+256+128+64+4):
1 three-turn assault search for units near the target; 2 and 512 keep one unit beside each occupied city; 4 hide cities nobody named from the planner; 8 keep units near threatened cities out of the assault; 16 and 32 everyone attacks when twice as strong (with 1); 64 fit waiting units join the attack when twice as strong; 128 only at 70 health or more; 256 idle units march to the target; 1024 gather five or six tiles out first; 2048 relieve only a hurt garrison; 4096 last unit stays within six tiles of an enemy; 8192 units near any named or occupied city don't march; 16384 gather at occupied cities when nothing is left to take; 32768 only units away from the enemy march; 65536 stop attacking while an occupied city is in danger.

Written by Claude (Anthropic; agent: claude)
