# 2026-12-31: Playing every order of a small fight finds rule holes that single cases miss

The fix for #4604 covered melee supporters. An Archer in the same place still left the city empty, attacked or not, because `movement.rs::reserves` and `cut_supporters` skipped ranged units.

- **Method:** put five units round one fallen city, give each a hold or one of six steps (16,807 order sets), resolve each with the real engine, and assert one sentence: the city never ends empty while an enemy that can take it was ordered in and lives. A release build plays about 240,000 such turns a second on four threads, so 5.4 million took 23 seconds. It found #4604 on the commit before its fix, without being told where to look.
- **In the tests:** `reinforcement_tests.rs::a_fallen_city_is_never_left_empty_beside_an_enemy_ordered_in` plays a small set of these on every run.
- **Unit types mostly don't matter to who ends up where.** Over 8.2 million turns, class, orders and who died decided every position and city owner, except where two rival attackers compared force. One unit per class is enough for such a test. Checked on flat ground, Spearman to Cavalry, without aircraft or boats.
- **A case the test skips is a case with a bug.** The first version skipped garrisons that attack out, because the rule was not settled. Once it was, removing the skip found two more ways to leave the city empty (#4807).
- **It only checks what is written down.** It can't find a rule nobody stated.
- **Vary the start, not only the orders.** The first version always had a garrison, so it missed the same bounce at a city whose garrison was shot dead before anyone moved. The review found it. List what earlier phases can leave behind and start from each.
