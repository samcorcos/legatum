# A campaign at a broken city looked stalled while it was winning

2026-12-11 (#1476). The campaign stall check compared the city's HP plus Walls with last turn's.
Once both are 0, every further blow lands on the garrison, so the total cannot fall again: an army
killing a fresh defender every turn (the AI buys one each turn) was counted as stalled and would
have been told to "keep attacking or take command". The fix counts any member damage on the city's
tile as progress (rules 137).

Found by driving a real campaign in the browser build (three Horsemen beside a 1 HP city in the
walls fixture): turn 1 broke the city, turns 2 and 3 killed a bought Spearman each, and the city
fell on turn 3. A check that measures progress through one number should be tested at the point
where that number bottoms out.
