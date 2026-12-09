# Hard Mongols: Keshig `Horsemanship` research push, `win_plan` queue/Walls/multi-front peace fixes, and early-rush survival (2026-12-09)

## Diagnosis

In the Rules 124 censuses (`e8341f6f` and `c4406d2d`), Hard Mongols sat near the bottom (`~10.2%` WR) despite ranking `#2` in conditional `WR | Alive` (`22.3%`) because `Alive%` was dead last (`49.6%`) with `16.9%` `<= T80` deaths (mostly to Sparta), `12.2%` `T81..160` deaths (multi-front dogpiles), and `1.01` Settlers lost per game. Replaying losing seeds (`2210003`, `2210053`, `2310001`, `2310004`, `2310007`, `2310013`, `2310014`) alongside winning human Mongols games (which unlocked Keshigs by T30–T37 and built `Horseman`/`Cataphract` rather than `Spearman`) exposed four compounding bugs in shipped Hard (`SearchConfig::experimental_full()` with `win_plan: true`):

1. **Turn-1 unbuildable `Masonry` waste (`research.rs`, `search/win_plan.rs`):** On Turn 1 of every Hard Mongol game, `!c.walls && assessed_border_threat` set `signals.urgent = true` and `is_military_tech(TechId::Masonry)` hard-forced `Masonry` ahead of `BronzeWorking`, wasting Turns 1–11 on a Walls tech Mongols cannot build (`MongolsNoWalls`). `win_plan::tech_intrinsic_value` likewise awarded `+220..+640` for unbuildable `Walls`/`UpgradeWalls`/`StarFort`.
2. **Dead `Horsemanship` (Keshig) push & `win_plan` queue ping-pong (`research.rs`, `search/win_plan.rs`):** Since the Rules 104 split (`IronWorking` / `Horsemanship`), `research.rs::mongol_iron_push()` still checked `!known.contains(&TechId::IronWorking)`. Because `IronWorking` always outscored `Horsemanship`, `mongol_iron_push()` turned off the exact turn `IronWorking` finished—killing the `Horsemanship` bonus before it was ever researched and delaying Keshigs to T58–T74. Separately, when `win_plan::refine_research` computed `new_queue == view.research.queue`, it returned early without stripping `research.rs`'s conflicting `Order::SetResearchQueue`, alternating two techs every even/odd turn (also filed globally as `#1283`).
3. **Multi-front peace-decline skip (`search/win_plan.rs`):** When Hard Mongols faced a `>= 2`-front dogpile (`2310013` T89–T90 vs Celts + Germany), `diplomacy.rs` emitted `RespondToProposal { accept: false }` and `win_plan::refine_diplomacy` skipped it via `already_responded`.
4. **Early-rush production thrashing & unwalled vulnerability (`threat.rs`, `production.rs`, `military.rs`):** Under siege, `plan_emergency_production` (`Archer`) and `plan_threat_defense` (`Spearman`, which excluded Mounted units) overwrote each other turn-by-turn, producing zero defenders for up to 9 turns; `keep_committed_settler` and `early_defender` kept building Settlers, `Spearman`, and 1-city Wonders (`MaribDam` at T17) while under war rush; and `military.rs::defend()` froze defenders on the far side of an unwalled city beyond radius 4.

## Fix & Code Budget

- **Research & Keshig timing (`research.rs`, `search/win_plan.rs`):**
  - Excluded `TechId::Masonry` from urgent `military_first` when `mongol_horde() && rule_on(MongolsNoWalls)`, included `BronzeWorking`/`IronWorking`/`Horsemanship` in `mongol_iron_push()`, extended `mongol_iron_push()` until both `IronWorking` and `Horsemanship` are known, and raised the `Horsemanship` push bonus (`250 -> 350`).
  - In `search/win_plan.rs` (gated on `faction == Faction::Mongols`): skipped unbuildable `Walls`/`UpgradeWalls`/`StarFort` bonuses in `tech_intrinsic_value`, preserved `research.rs`'s `BronzeWorking`/`IronWorking`/`Horsemanship` rush (the all-faction `new_queue == view.research.queue` strip was subsequently merged on `master` in `#1284`).
- **Multi-front dogpile peace (`search/win_plan.rs`):**
  - Unified `mongol_dogpile` (`active_wars >= 2 && (base.values[6] < 0 || ctx.threatened_cities > 0)`) with `byz_cap_threatened` under `override_decline` so free/favorable non-VP-threat Peace offers override a prior scripted decline on multi-front wars (leaving 1v1 wars and VP-hold rivals declined).
- **Early-rush survival & defense (`threat.rs`, `production.rs`, `military.rs`):**
  - Included Mounted units in `threat.rs::plan_threat_defense` for `mongol_horde()` and preserved in-progress non-obsolete defenders across `plan_emergency_production` <-> `plan_threat_defense` to stop thrashing.
  - Dropped committed Settlers in `production.rs::keep_committed_settler` when unwalled Hard Mongols are at war with `< cities + 2` army (plus raised unwalled early `army_floor` and war gate), dropped Ancient `Spearman` from Hard Mongols `early_defender` (building `Horseman`/`Archer` that beat Hoplites and upgrade to Keshigs), and guarded unwalled 1-city capitals with `< 3` army against starting Great Works.
  - Allowed `military.rs::defend()` home-radius movement for unwalled Mongol defenders covering an attacked city.
- **Strict `#1160` net-zero `crates/ai/` line budget:**
  - Retired dead superseded `crates/ai/src/search/tactics.rs` (334 lines + dead `SearchConfig` plumbing in `search/mod.rs` and `scripted.rs`; zero callers outside `crates/ai/` or in open PRs, superseded by `search/joint_tactics.rs`).
  - Added positive + control unit tests in `crates/ai/src/research.rs`, `crates/ai/src/search/win_plan.rs`, and `crates/ai/src/production.rs`.

## Verification

- **Untouched 1,280-game held-out paired 8-player Hard FFA (`ai-bench.yml`, run `48394581270`, candidate `b8e39903` vs pinned `origin/master c4406d2d`, seeds `2410001..2411280`, 16 × 80 shards, 9 default factions, 0 panics):**
  - **Mongols (`1,132` seats):** **`115/1132 (10.16%) -> 167/1132 (14.75%)`**, **`+4.60 pp` (`+45.2%` relative)**, flips **`+130/-78`**, exact two-sided McNemar **`p = 0.0004`**, **VP Share Δ `+2.24 pp`** (Avg VP `3.14 -> 3.92`).
  - **Mechanistic metrics (all 16 shards, `1,132` Mongol seats):** Survival `49.56% -> 59.19% (+9.63 pp)`, `<= T80` deaths `16.87% -> 14.66% (-2.21 pp)`, `T81..160` deaths `12.19% -> 7.77% (-4.42 pp)`, `> T160` deaths `21.38% -> 18.37% (-3.01 pp)`, End Cities `3.84 -> 4.77`, Cities Captured `3.75 -> 4.31`, Buildings Completed `34.78 -> 40.95`, Settlers Lost `1.01 -> 0.86`.
  - **Surgical isolation:** **`0/148` non-Mongol lobby diffs** (excluding `wall_ms`).
- **528-game screening (`ai-bench.yml`, run `48391099504`, `b8e39903` vs `c4406d2d`, seeds `1410001..1410528`, 488 Mongol seats, 0 panics):**
  - Mongols **`40/488 (8.2%) -> 72/488 (14.8%, +6.6 pp [+80.0% rel], flips +56/-24, p = 0.0004, VP Share Δ +2.60 pp, #1 in the 9-faction lobby)`**; combined across both disjoint banks (`1,808` games / `1,620` Mongol seats): `155/1620 (9.57%) -> 239/1620 (14.75%, +5.19 pp, +186/-102, p < 1e-6)`.
- **Unified 3-part public human-play gate (`tools/sim/human_bench.py`, `b8e39903` vs `c4406d2d`, 0 panics):** **`Gate: PASS`**
  - **Proxy v7 (`16` paired games, seeds `1..16`):** Hard stop `16/16 (100.0%) -> 16/16 (100.0%, +0.0 pp, +0/-0, p = 1.0000)`, Proxy win `0/16 -> 0/16`, median Hard win turn `T270.5 -> T260.5`, 0 stalls/draws.
  - **Checkpoints (`14` scenarios / `224` paired runs):** `86/224 (38.4%) -> 86/224 (38.4%, +0.0 pp, +0/-0, p = 1.0000; war-sparta-next-door-t101 +6.9, war-mongol-rush +3.1)`.
  - **Recorded human games (`3` games / `192` salts/mode across `rome-1/2/3`):** `pooled all hybrid counter 25.0% -> 26.0% (+1.0 pp)`, `pooled all race cities 4.9 -> 4.9`, `conquest 0.0 -> 0.0 / 33.9 -> 33.9`, `Gate: PASS`.
- Note: the rebased PR head onto `master c0b6c3e` (which merged Byzantium `#1261` and the all-faction `win_plan` research-queue strip `#1284`) carries identical Mongol behavior, unifies `override_decline` with `byz_cap_threatened`, adds unit tests and docs, and trims `crates/ai/` by `-79` net total lines (`+322/-401`).

## Lesson

When a rule change splits a faction's signature unlock out of an older tech (Rules 104 `IronWorking -> Horsemanship`), a helper gated only on the old tech (`!known.contains(IronWorking)`) silently turns off right before the new tech is researched. Combined with `is_military_tech(Masonry)` overriding `MongolsNoWalls` on Turn 1 and `win_plan`'s queue ping-pong, Hard Mongols lost 30–45 turns of their Keshig power spike every game. Fixing those four replay-verified bugs lifted Mongols by `+4.60 pp` (`p = 0.0004`) and `+9.63 pp` survival on 1,280 untouched games with `0/148` non-Mongol diffs and `-79` net total (`-259` net production) lines in `crates/ai/`.
