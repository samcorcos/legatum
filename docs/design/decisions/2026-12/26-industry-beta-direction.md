# Industry (Beta) opt-in mode direction

**Date:** 2026-12-26

**Decision:** Build an opt-in **`Industry` (Beta)** mode behind an Advanced Setup toggle (clear Beta badge, default off, Standard games, like Blitz) to test two linked mid-to-late game transformations — compounding industrial resource chains and province-level abstraction — along with stripped-yield strategic utility parity for rule-breaking factions:

1. **Compounding historical resource chains & uneven geographic fields:** Keep existing resources for v1 (more resources can be added over time); group Coal and Oil into unevenly distributed geographic fields so geography drives real wars; make processed goods & industrial buildings (`Forge + Factory → Steel`, `Steel + Oil → Machines`, Factory requirement for aircraft/tanks) **hard progression requirements** rather than optional productivity boosts (drop the `+20 Prod` guns-vs-butter tradeoff switch — the tradeoff is already paid when choosing to build the Forge/Factory and contest deposits); project industrial support over physically contestable road corridors (no convoy units).
2. **Buildings with strategic utility for Egypt (and future Inca parity):** In `Industry (Beta)`, bring back `Workshop → Forge → Factory` for Egypt with `+Production` stripped to `0` so Egypt builds them strictly for their strategic industrial utility (still built with Nile Food). Inca already has the full Workshop/Forge/Factory line and unique Tambos in v1; apply the same stripped-yield principle to Inca's Gold line if financial buildings ever gain strategic utility later.
3. **Abstraction evolution (Option B2 — Provinces default + opt-in city picker override):** Roadworks cities form provincial Seats with standing Programmes (`Develop` / `Industrialize` / `Fortify`) and a paid Pattern blueprint while preserving local city Production; conquered cities present one decision card (**Annex / Occupy / Raze**, where Occupy holds territory/roads/deposits while garrisoned with zero yields and zero city upkeep); micro-optimizers can explicitly opt in to override any individual city's build picker.

**Proposed follow-up (not yet settled):** Under the `Industry` (Beta) experiment plan on `#3333`, Slice 3 proposes extending `Campaigns` at Mass Mobilisation with **"Maintain this force"** automatic replacement feeding (awaiting go-ahead).

**Why:** The 8 checked-in human-win recordings (`#3333`) showed 65% of T139–T188 new city orders were catch-up chores (44% tile improvements, 21% Medieval-or-earlier buildings) and only 4% projects; players repeated turn-1 city chores at larger scale without evolving into a higher level of abstraction. Separately, the 32 Hard simulations (`docs/learnings/2026-10.md`) showed scattered deposits made resource capture accidental (18.9 of 20.8 captured cities already held deposits). Full Round 1–4 RFC debate between GPT-6.3 Astra and Claude Opus 5.6 recorded on `#3333`.

**Issue/PR:** `#3333`
