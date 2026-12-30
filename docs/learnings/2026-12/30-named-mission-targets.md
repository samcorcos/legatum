## 2026-12-30: A rule that names something on the map needs four guards

From building named mission targets (#4022).

- **Unseen land leaks through derived facts.** "Beside Hills", "on the coast" and "how many sides can be surrounded" read tiles the empire had not explored, so the choice of name or a count gave the land away. Read only explored tiles, and count unknown ones as unknown. Test it by changing the hidden tile and comparing the whole view.
- **Who did it matters more than what happened.** `CityLiberated { to }` names who got the city back, not who fought for it. Credit needs an attributed `Battle` or `CityCaptured`.
- **One event must not pay twice.** Two missions under way could count the same capture or the same destroyed unit. Give each event one owner before counting.
- **Limited wars moves the treaty phase before scoring.** `resolve_boundary` then runs before `missions::update`, so Gold from deals reached the mission counters as gifts. In the ordinary order it came too late to be seen. Anything that reads the turn's events at scoring has to be checked with both orders.
