# Which positions still need the old technology tree?

At the stockpile merge (`8c4ca545bc`, rules 211), both trees use stockpiles.
Changing the tree would change research and spending in old positions.
Keep the old tree available while the Hard benchmark uses it (#3932).

Run `python3 scripts/test_industry_fixtures.py` for one row per setup, including
the path inside a file with several cases, save version, setup Industry flag and
experiment Industry flag. `None` means absent. The inventory reads repository
fixtures before any version substitution or upgrade. It excludes views, memories,
orders and reports without a full setup.

| Checked-in source | Both flags absent |
| --- | ---: |
| Scenarios | 61 |
| Human replay games (rules 184) | 24 |
| Web end-to-end saves and postgame fixtures | 10 + 3 |
| Core and WASM saves and tapes | 2 + 17 |
| Historical Proxy setup files | 2 |
| Simulator (six fixed tapes, two compressed tapes, one archived initial state, eight decisive positions) | 17 |
| Rules 49 and 50 upgrade inputs | 2 |
| AI tests, AI source fixtures and search fixtures | 20 + 4 + 5 |
| **Total** | **167** |

The three mixed simulator tapes have both flags set. None of the 24 recorded
human games qualifies as a post-stockpile Industry win. This says nothing about
unpublished games. The 14 checkpoints reuse scenarios. The live Proxy runs
already select Industry through the CLI default.

## What happens today

| Input | Result |
| --- | --- |
| New solo, spectator or hosted game | Even stale preferences select Industry. Lobby and staging set the outer flag. Starting the game turns on the experiment. |
| Raw setup | Both flags default off. An experiment alone also selects Industry. Starting a game preserves the outer flag. |
| Same-version save | Loading preserves the recorded state. False flags are omitted. The loader does not start a new game. |
| Older player save | The web client can hand it to a retained build with matching rules. Hosting a save rejects a rules mismatch. Joining a room requires matching build label, rules and protocol for redirection. |
| Marked fixture | Rust and web helpers replace `current` with the running version. The 86 marked positions include 61 scenarios, ten end-to-end saves (four of them only for [filming](../../media/README.md)), 14 WASM fixtures and one postgame fixture. |
| Recorded human position | The unchecked decoder skips version and hash comparisons. For older numbered positions with empty stocks, the stockpile merge initializes stock. It leaves the tree unchanged. |
| Tape or recording | Tape format 6 and historical formats 4 and 5 carry setups. Checked replay compares the initial hash and every turn. Recording replay also checks compatibility. |

A rules bump alone cannot protect marked fixtures or unchecked readers. Before
retiring either flag, verify refusal or a separate replacement for each old input.

## What the next benchmark needs

Follow the [human benchmark procedure](../../sim-results/human-bench/README.md).
Start with authorized Industry wins recorded after stockpiles. Verify each on
its recording engine with zero hash mismatches. Keep new anonymized cases held
out and separate from the old scores. Cover hybrid, storm and race replays,
air cases, defense, stopping the leader and timing attacks, with at least one
held-out position per category. Recalibrate on identical builds with disjoint
salts and establish a new stockpile baseline. Verify the old training tools can
run independently. Only then ask for independent coverage review and the
maintainer's decision on replacing the gate.
