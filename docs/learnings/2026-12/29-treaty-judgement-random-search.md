# Judge treaties against every way the others may land (2026-12-29, #4041)

- Three review rounds each found new ways an AI could sign itself out of the game under Limited wars: it judged each treaty alone, then took unsigned offers, later deadlines and even treaties it had just signed as certain. A signed treaty can still lapse the same turn (its proposer withdraws it, or an army takes one of its cities first).
- What ended the rounds was a test with an oracle, not another case: random occupations, deadlines and offers, played out by the real engine with and without the AI's answers (`no_answer_ruins_a_team_that_waiting_spares` in `crates/ai/tests/limited_wars.rs`). The first 400 seeds were clean on broken code; the failures were about 1 in 1,000. Run thousands before trusting it, and check that it fails on the old code.
- One seed (10528) stays open on purpose: the outcome turns on a treaty between two rivals that the AI can't see.
