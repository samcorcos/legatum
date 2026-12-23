# Lines about land and third parties named an empire you hadn't met

Date: 2026-12-23
Issue: #2805.

- **Seeing a unit is meeting its empire; seeing its land isn't.** So names leak where a line speaks of explored land, a wonder race, a goal city or an ally's enemy, not in fights.
- **In Rust, a name goes through `founding::empire_if_met` (a player) or `moments::teams_named` (teams).** Call `empire_of_player` and `empire_name` only where the empire must have been met: your own team, a treaty partner, someone you are at War with.
- **The web still names them** in the supply holders (`resources.ts`), a wonder lost (`SeatBar.tsx`), a goal city's holder (`goalCities.ts`, `GoalActions.tsx`) and core reasons (`format.ts` `rename`).
