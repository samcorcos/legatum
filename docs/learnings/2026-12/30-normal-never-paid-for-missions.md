## 2026-12-30: The Normal AI never sent a mission's Gold

From measuring the mission trees (#4022).

- **What we saw:** in 400 six-player Normal games on master (seeds 950001 to 950400) every game ran to turn 500 and nobody won on Victory Points. With the rebuilt mission trees 16.5% still did. Every mission with a gift or subsidy was finished 0% of the time on Normal, while Hard finished most of them in a third to nine tenths of its games.
- **Cause:** `plan_coalition_gift` returned early unless the AI was Hard. That was meant for aid between allies, but the same function pays the Gold a mission asks for.
- **Change:** only the ordinary aid is kept to Hard. A test checks that Easy and Normal pay for their missions. Normal games that reach turn 500 fell to 4.5%, and Easy ones from 100% to 11%.
- **Lesson:** benchmark missions on every difficulty. Hard alone hid this, because the gate was by difficulty. A mission finished 0% of the time is a missing order, not a hard mission.
