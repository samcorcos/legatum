## 2026-12-08: Hard Aztecs Part 2 observes 17.48% WR on 600 fresh held-out Rules 119 games (Closes #1088)

- **Cause:** After PR #1090 merged (historical Rules 118 run: `14.79%` pooled across 1,800 games, `13.56%` on 600 fresh held-out games), diagnostic telemetry across those 1,800 games showed Hard Aztecs still led through T150 (`5.68` cities) but trailed top factions in buildings (`49.5` vs `66.0` Switzerland / `57.4` Germany) and production (`27.2k` vs `33–34k`), while `flower_wars_campaign_value` inflated campaign scores for heavily defended rival cities and `aggression = 45` kept war declarations high (`2.34` wars/game, `4.19` captures vs `4.76` losses).
- **What changed (scoped strictly to `(Faction::Aztecs, AiDifficulty::Hard)` — no core rules, no Easy/Normal pin changes, `multifront_war_cap` stays `0`):**
  1. `crates/ai/src/tactics.rs`: `flower_wars_campaign_value` returns `0` for Hard Aztecs so heavily defended enemy cities do not inflate campaign-target scores (tactical `flower_wars_value` melee kill priority remains active; Normal/Easy unchanged).
  2. `crates/ai/src/production.rs`: adds the `+250` core Production/Science/Economy building priority (`Workshop`, `Library`, `University`, `ResearchLab`, `Forge`, `Factory`, `Market`, `Bank`) for Hard Aztecs when `!threatened && t.army >= cities` (matching Hard Mongols `#1077`).
  3. `crates/ai/src/knobs.rs`: updates Hard Aztecs base knobs in `Knobs::for_faction_difficulty` from `75/55/85/100/45` to `75/55/90/100/20`.
- **Evidence (GitHub Actions `ai-bench.yml`, Rules 119 `origin/master` `c6c9dd171` [includes PR #1090] vs `6c04cf564`, plain shipped Hard, 6-player standard 9-faction FFA, 0 panics / 0 stalls):**
  - **Fresh held-out confirmation (600 paired games, never used during tuning; 389 Aztec seats; runs `47948018278`, `47948023445`):**
    - Observed Aztecs WR: `60/389 (15.42%) -> 68/389 (17.48%, +2.06 pp over PR #1090)`, paired win flips `+35 / -27` (exact two-sided McNemar `p = 0.3742`), VP flips `+154 / -142 / =93`.
    - `130001..130300`: `33/186 (17.74%) -> 30/186 (16.13%, -1.61 pp, +10/-13)`.
    - `140001..140300`: `27/203 (13.30%) -> 38/203 (18.72%, +5.42 pp, +25/-14)`.
    - Both fresh held-out cohorts observed >16% WR (`16.13%` and `18.72%`).
    - Non-Aztec lobby invariance: `0/211` differences in recorded game fields excluding wall-clock time.
  - **Tape pins:** all three Easy/Normal mixed digests (`default_ai_tapes_are_pinned`) remain byte-identical; only `scripted_hard_city_fire_tape` updated (`2097033939950230538`).
  - **Designer-seat note:** private `hill_suite` `cells.json` is not present on this machine; requires a `#1121`-specific maintainer FFA-only gate exception or external 96-pair hybrid run.
