# Parameterized sim seats are not shipped Hard unless `--search` is given

2026-12-08, #961 (Class C screening).

`legatum-sim --difficulty hard` with no parameter file builds each Hard seat through the app's `make_brain`: a `SearchBrain` running `SearchConfig::experimental_full()` over scripted Hard. A seat that gets `--ai-params` or `--opponent-params` is built as a plain `ScriptedBrain::with_params`, with no search layer, so even an empty or stock parameter file plays a different game (seed 70001, 4 eight-player games: every winner changed). An 88-game smoke with an empty `--opponent-params` file put the parameterized half 5.7 points of win rate and 18 points of VP share behind the shipped half.

Passing `--search k=0,jt,vf,wp` (the same layers as `experimental_full`) wraps every scripted Hard seat, parameterized ones included, in that search; then an empty parameter file reproduces the shipped game exactly. `tools/ai-prune/screen.py` always passes it. Any gene A/B that uses parameter files against shipped Hard needs the same flag, or it measures "plain scripted vs search Hard" instead of the gene.
