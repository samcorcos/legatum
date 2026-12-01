# Byzantine Heir: preserved concept

This archive is the bounded preservation prerequisite for [#487](https://github.com/samcorcos/legatum/issues/487). The Heir remains an active mechanic at the source snapshot; this document does not implement its removal or the Walls of Constantinople replacement.

Status: rules 81 removed the Heir and its refuge and added the Walls of Constantinople ([#662](https://github.com/samcorcos/legatum/pull/662)). Everything below still describes the source snapshot.

Source snapshot: [e09fbb9376761ec614bcd6f2d9a0fa8e7d04e072](https://github.com/samcorcos/legatum/tree/e09fbb9376761ec614bcd6f2d9a0fa8e7d04e072), rules version 74 (2026-12-01 UTC). All paths and function names below refer to that snapshot, so they remain recoverable after removal. This is a historical implementation record and future-reuse backlog, not the current rules reference or a new faction decision.

## Preserved concept and rules

The concept joins a movable, capturable victory objective to dynastic survival: an expensive civilian is worth protecting, rivals can take its points, and sheltering it away from the capital can preserve the empire after a capital defeat.

- Only Byzantium can train `UnitKind::HeirToTheThrone`. At this snapshot the cost is **800 Production**, with 2 movement and no combat strength or ranged attack. It cannot be bought with Gold and requires no technology. The cost is explicitly provisional in `crates/core/src/data.rs::HEIR_COST`; it is not a future balance recommendation (`unit_stats`, `economy.rs::unbuyable`).
- There is at most one Heir per originating Byzantine empire, including one held by a rival or barbarians. `Unit::heir_of` records the originating empire independently of current `owner`. Capturing another empire's Heir does not replace that identity. Retraining becomes possible only when that empire's Heir no longer exists. Other cities' active production and queues block duplicate training, and completion checks again (`economy.rs::heir_check`, `rules/cities.rs::complete_item`, `goals.rs::heir`).
- The Heir is a **held goal worth 2 VP**, not a permanent award. Its non-barbarian owner receives the points; barbarians holding it means nobody scores. Changing hands removes the old holder's points and awards the new holder's. The holder may disband it, removing the points and permitting its originating empire to train another (`goals.rs::heir_holder`, `holders`; `scoring.rs::check_held_goal`).
- Ordinary civilian capture supplies the counterplay. The original empire must recover a captured Heir rather than training a substitute while it lives. Its position and identity are public even outside normal unit visibility (`view.rs`, `app/src/heir.ts`). This makes the objective contestable and the VP change legible rather than a hidden quest.
- A city sheltering a Heir counts as holding goal VP for the city-purchase protection check (`buy_city.rs::holds_goal_vp`). This dependency must be considered when removing or reusing the objective, not just its score display.

## Succession and refuge

The collapse rule concerns Byzantium's **current** capital, not only its original capital. Before resolving its capture, `buy_city.rs::capital_fall` checks `refuge_city`: the Heir of that Byzantine empire must still be owned by it and stand on another city it owns. A captured Heir, one in the capital, or one merely travelling outside another owned city gives no refuge. The core refuge predicate does not require Walls, a garrison or absence of resistance; those are distinct from AI preferences.

With refuge, the captured capital still falls, but the other cities remain Byzantine and the refuge becomes the capital (`rules/battle.rs::capture_city`, `Event::HeirRefuge`). Without refuge, the other Byzantine cities fall to the same captor through ordinary capture in city-ID order (`Event::CapitalFell`); ordinary elimination handles units left without a city. The decision is made at the moment of capture, so simultaneous movement and combat order matter. The simulator's collapse-rule ablation can disable this behavior; barbarian captors do not trigger it.

This is the old succession exception that #487 intends to remove while retaining capital-collapse consequences. The future Walls project has different capture and scoring semantics; copying held-Heir transfer behavior into it would contradict the approved issue.

## AI dependencies and lessons

These are source-established behaviors and existing regression lessons, not new simulation results or proof that the policy is optimal.

| Area | Snapshot behavior and reuse lesson |
| --- | --- |
| Training | `crates/ai/src/goal_forge_heir.rs::heir_value` waits for at least three cities, sufficient time, an unthreatened/defended city and a non-Scout military unit within one hex. `production.rs::Tally::heir_pipeline` prevents several cities choosing the same unique objective in one planning pass. Availability alone is insufficient when simultaneous orders share a pre-turn view. |
| Shelter and travel | `protect_heirs` protects every Heir held, including a captive. `heir_refuge` considers reachable owned cities within eight hexes without resistance, comparing threat plus journey exposure, then Walls, nearby guards and distance. `heir_journey_risk` checks the movement path for visible interceptors; default `heir_route_risk_weight` is 500 in `params.rs`. A safer destination does not imply a safe journey. |
| Capital defense | `byzantium.rs` values the capital's dependent cities when no refuge exists; `byz_capital_guard` defaults to 100. A threatened capital incurs a 300-point shelter penalty for the empire's own Heir, encouraging evacuation unless the journey is worse. Removing refuge changes both defensive valuation and evacuation incentives; it does not by itself prove stronger capital tactics. |
| Protection and rivals | `heir_unguarded` feeds city garrison/Wall production. `military.rs::attack_targets` values visible Heirs, `heir_in_city_value` feeds city denial in `victory.rs`, and `held_goal_denial` feeds diplomacy. Reuse needs behavior for the original owner, captor and rival attacker, including barbarian-held objectives. |
| Shared code | `goal_forge_heir.rs` also implements Germany's Foundry goal, and held-goal denial covers other objectives. Removing the Heir must preserve those unrelated paths. A module's name is not a deletion boundary. |

Useful existing regression references at the snapshot:

- `crates/core/src/goals_tests.rs`: faction restriction/unbuyability, one-at-a-time retraining, ownership scoring, and separate identities for multiple Byzantine empires.
- `crates/core/tests/buy_city.rs`: `taking_byzantiums_capital_takes_every_byzantine_city`, `the_heir_in_another_city_gives_refuge_and_that_city_becomes_the_capital`, and collapse ablation.
- `crates/ai/src/goal_forge_heir_tests.rs`: one-per-planning-pass training, sheltered behavior, route interception, unguarded-city investment and rival targeting.
- `crates/ai/src/byzantium_tests.rs::a_threatened_capital_sends_the_heir_to_another_city`: evacuation dependency.
- `app/src/heir.test.ts`, `app/src/test/forgeHeir.wasm.test.ts`, `app/src/test/heirBorn.wasm.test.ts`, `app/e2e/tour/heir.spec.ts`: status text, engine integration, birth presentation and rendered tour.

## Art and presentation references

The historical asset is a young adult 11th-century Byzantine imperial heir in court mantle and small diadem, painted as a complete miniature on a neutral pale stone base. The original prompt calls for a transparent square background and no text or scenery. The later base-edit prompt describes a flat magenta source background; these are separate production stages, not interchangeable asset requirements.

| Reference at the snapshot | Purpose |
| --- | --- |
| `app/src/assets/units/prompts/byzantine-heir.prompt.txt` | Subject, historical costume, miniature composition and original art direction. |
| `app/src/assets/units/byzantine-heir.art-pass-3.prompt.txt` | Base-only correction instructions; preserve the figure, pose and framing. |
| `app/src/assets/units/byzantine-heir-{48,64,256}.png`, `byzantine-heir-card.png`, `byzantine-heir-panel.png`, `byzantine-heir-roundel.svg` | Checked-in display derivatives (all under the same units directory). |
| `app/src/assets/icons/unit-heirtothethrone.svg`, `app/src/unitArt.ts` | Icon and unit-to-art mapping. |
| `app/src/ui/HeirNote.tsx`, `app/src/heir.ts` | Birth/status presentation and holder-aware map labels. |
| `tools/art/sources-manifest.json` | External master entry `app/src/assets/units/byzantine-heir-source.png`: 1,095,122 bytes; SHA-256 `51c290aaed056a9f2e709b6a0dd18d1e9f74014ded26c20f9d13a3fb9d61d671`. Fetch procedure is in `CONTRIBUTING.md`; the master is not checked into git. |

This document records references only: it neither fetches nor republishes the master, regenerates derivatives, nor certifies a new art pass. The Byzantine costume is not automatically suitable for a different people; future reuse needs its own historical and visual review.

## Future reuse and removal boundary

Preserve the design possibility of a visible dynastic figure whose survival or capture changes a faction's position. No future faction, name, cost, VP award or succession rule is selected here. Any reuse must establish its historical fit, compensating drawback, production opportunity cost, capture/recovery counterplay, AI behavior and simultaneous-turn semantics before implementation.

The approved replacement and remaining numerical questions live in [#487](https://github.com/samcorcos/legatum/issues/487); capital-defense coordination lives in [#482](https://github.com/samcorcos/legatum/issues/482). This archive satisfies only the preservation prerequisite. Future implementation must remove obsolete active rules/code and update live documentation, UI, AI and art wiring together, with the normal rules-version and replay checks. Do not retain an unused live Heir mechanic solely for possible reuse, and do not treat this archive as evidence that the Walls replacement has shipped.
