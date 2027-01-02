# The first five cities may join provinces once you have a province (2027-01-01)

**Decided by the maintainer:** "Alright, then yeah, let's just make it unlocked as soon as you have a province."

Previously, giving one of the first five cities to a province (`Order::JoinProvince`) and taking any province city back (`Order::RunByHand`, bordering or not) waited until the Industrial Age (`FREE_CHOICE_ERA = 4`, [31-first-five-may-join-provinces.md](../2026-12/31-first-five-may-join-provinces.md)). Requiring a province first keeps the opening cities under manual control (Principle 3) and prevents handing the capital to a governor on Turn 1 for the +10% rounded-up build bonus.

**Chosen by the agent, open to his correction:**

- **Stays unlocked after the last province ends.** `ProvincesView::free_choice` checks `Provinces::next_id > 0`, so once an empire forms its first province, moving cities between your hands and provinces stays open even if its last province later ends (including during a same-turn swap that takes the last province city back).
- **The Cities replacement list is removed.** Because any province city can be taken back from its own city panel as soon as a province exists, the separate Cities-panel replacement list (`<Replacements>`) is gone. The post-loss offer card (`ProvincePrompts`) stays.
- **Replacement offers only when running all five.** Losing a hand-run city prompts the post-loss offer card only if the empire ran all five cities before the loss. Before this change, every permanent loss before the Industrial Age prompted an offer; now the earlier Industrial-era rule applies whenever a province exists, so a player who already gave a city away or declined an earlier offer is not asked again.

**Supersedes:** the Industrial Age wait in [31-first-five-may-join-provinces.md](../2026-12/31-first-five-may-join-provinces.md).

Issue: #5373.
