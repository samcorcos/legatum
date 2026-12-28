# Industry (Beta) — Composable Raw-to-Manufactured Material Chains

**Date:** 2026-12-28
**Decided by:** Maintainer (@samcorcos), following a 5-round cross-model RFC debate (Gemini, GPT-6.3 Astra, Claude Opus 5.6) on [#3691](https://github.com/samcorcos/legatum/issues/3691).

## Decision

Replace Industry (Beta)'s late-bolted `Factory → Steel` / `min(Steel, Oil) → Machines` model with three plain, composable continuous-supply building converters, an Iron Mine yield tech, and a clean one-material-per-unit progression (strictly behind `RuleExperiments::industry`):

1. **Three plain continuous-supply building recipes (no stockpiles, no conditional multipliers, no material-choice substitution, no micromanagement):**
   - **Forge / Ruhr Foundry** (`Iron Working`, Industry cost **180 Production, Pop 3**, retains +3 Prod / Germany +6 Prod / Egypt 0 Prod): **`1 Iron → 1 Steel`**
   - **Munitions Works** (`BuildingKind::MunitionsWorks`, `Industrialization`, independent building — no Factory prereq): **`1 Niter + 1 Coal → 1 Munitions`** (assembled on demand, 1 per working Munitions Works)
   - **Factory** (`Industrialization` +5 Prod / Egypt 0 Prod; assembly active at `Combustion`; retains Forge tier underneath; no Coal requirement in Industry): **`1 Steel + 1 Oil → 1 Machines`** (assembled on demand, 1 per working Factory; atomic upgrades reuse Steel)
   - Existing **Fertilizer Works** (`Industrialization`, `1 Niter → +2 Food/Farm`) and **Haber–Bosch Plant** (`Mass Mobilisation`, `1 Steel → 2 domestic Niter` at a working Factory, retaining Factory Machines assembly) remain intact.
2. **Iron Mine yield scaling via tech (instead of flooding the map with Iron deposits):**
   - **Steam Power** adds **`+2 Iron` supply per improved Iron deposit** (in Industry mode) so existing contested Iron mines scale up cleanly when Industrial/Machine-Age Steel and Machines demand ramps up, preserving resource wars.
3. **One explicit material per unit (zero `"Iron or Steel"` substitution):**
   - **Ancient & Classical:** all units **Free** (eliminating Forge-vs-Iron deadlock and keeping Classical rushes intact). Optional pre-Industrial **Siege** uses **`1 Steel`** (released once Siege is built in at Industrial), teaching `Forge → Steel` in Classical for every faction.
   - **Medieval:** `Pikeman` **Free**; `Crossbowman` & `Knight` **`Steel`**.
   - **Renaissance:** `Musketman` **`Niter`**; `Arquebusier` & `Cuirassier` **`Steel`**.
   - **Industrial:** `Rifleman` **`Munitions`**; `Field Cannon` & `Cavalry` **`Steel`**.
   - **Machine Age & World War:** `Trench Infantry` & `Infantry` **`Munitions`**; `Howitzer` & `Artillery` **`Steel`**; Armour & Aircraft **`Machines`**.
   - **Modern:** `Mechanised Infantry`, `Main Battle Tank`, Jets **`Machines`**; `Rocket Artillery` **`Munitions`**.
   - **Future:** `Hunter-Killer` **`Machines`**; `Combat Drone` **`Silicon`**; `Autonomous Armour` & Stealth Air **`Machines + Silicon`**.
   - *After the playtest, [Microchips](28-microchips-direction.md) replaces the materials above for jets, Rocket Artillery, Combat Drone, Autonomous Armour and Stealth aircraft.*
   - Rename Machine Age `TechId::Steel` display name to **`Indirect Fire`** in Industry mode (or globally if consistent).
4. **Clean UI & Game Log grammar:**
   - Building cards display plain arrow recipes (`1 [Iron] → 1 [Steel]`, `1 [Niter] + 1 [Coal] → 1 [Munitions]`, `1 [Steel] + 1 [Oil] → 1 [Machines]`).
   - Unit, build, and upgrade cards show **only their direct input** (`Uses 1 [Machines]`, `Keeps 1 [Machines]`, never leaking raw `Oil` beside a `Machines` refusal).
   - Header supply chips (`Steel`, `Munitions`, `Machines`) appear independently only when relevant (never abrupt `0/0` on tech completion).
   - Dedicated Oil-crisis turn-report moments (`Find Oil`, 5-turn `Renew`, `Show route`) and Inca Food/resource-for-Oil barter support late-game Oil pressure.

## Why

Live playtesting Germany in Industry (Beta) showed that (1) Steel/Machines arrived too abruptly at Era 5–6 with no earlier conversion loop, (2) Germany's Factory card hid Steel output while Early Tank upgrade cards leaked `Uses 1 Oil` next to a `Machines`/`Steel` refusal, and (3) conditional multipliers (`Coal` doubling) or fallback choices (`Iron or Steel`) add mental clutter that doesn't fit Legatum's board-game clarity. Splitting the economy into two independent branches — **Iron → Steel, then Steel + Oil → Machines** and **Niter + Coal → Munitions** — prevents early/mid-game single-resource lockouts naturally while keeping late-game Oil a genuine geopolitical crunch.

## Issue

- RFC [#3691](https://github.com/samcorcos/legatum/issues/3691) (Refs [#3333](https://github.com/samcorcos/legatum/issues/3333), [#3684](https://github.com/samcorcos/legatum/issues/3684), [#3689](https://github.com/samcorcos/legatum/issues/3689))
