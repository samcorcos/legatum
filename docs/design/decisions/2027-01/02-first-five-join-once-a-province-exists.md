# The first five cities may join provinces once you have a province (2027-01-01)

**Decided by the maintainer:** "Alright, then yeah, let's just make it unlocked as soon as you have a province."

Previously, giving one of the first five cities to a province (`Order::JoinProvince`) and taking any province city back (`Order::RunByHand`, bordering or not) waited until the Industrial Age (`FREE_CHOICE_ERA = 4`, [31-first-five-may-join-provinces.md](../2026-12/31-first-five-may-join-provinces.md)).

- **Unlocked as soon as a province forms.** Once an empire forms its first province, `ProvincesView::free_choice` becomes `true` and stays `true` even if that province later ends (tracked by `!provinces.is_empty() || next_id > 0`).
- **Why not from Turn 1:** Requiring a province first keeps the opening cities under manual control (Principle 3) and prevents handing the capital to a governor on Turn 1 for the +10% rounded-up build bonus.
- **Same controls, simpler fallback:** Each city's own panel holds `Join <Province>` / `Start a new province` and `Run this city yourself`. Because any province city can be taken back from its own panel as soon as a province exists, the separate Cities-panel replacement list is removed; the post-loss offer card (`ProvincePrompts`) stays when a player running all five cities loses one permanently.

**Supersedes:** the Industrial Age wait in [31-first-five-may-join-provinces.md](../2026-12/31-first-five-may-join-provinces.md).

Issue: #5373.
