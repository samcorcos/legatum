# Build plan

The maintainer approved the direction on 2026-12-16; this is the order to build it in. Built so far: increment 1 (issue 2034), behind `?desk=1`; what it still borrows from the old layout is listed in `docs/learnings/2026-12/16-desktop-frame-bridges.md`.

## Rules for the build

1. **One layer, behind a flag.** New code lives in `app/src/desktop/` (kit, console, rail, books, plates), turned on by `?desk=1` until it is the default. `GameScreen` has one branch, as the phone shell does.
2. **Every increment is playable.** Each pull request leaves a build where a whole game can be played with the flag on; screens not rebuilt yet show the current UI inside the new frame.
3. **Each pull request deletes what it replaces** once the flag is the default for that surface. A boundary test counts `max-height: 700px` blocks (30 today) and distinct `z-index` values, negatives included (35 today) and fails if either goes up.
4. **Floors in e2e.** `e2e/desk-clear-map.spec.ts` asserts the clear-map floors at 1000×600 and 1440×900 from the first increment: turn 75%, unit 65%, city 55%.
5. **Shared logic stays shared.** `unitLead`, the decision list, the forecast model, the build list model and the deal model are already separate from their panels or become so; desktop and phone read the same models.
6. **Review.** Each pull request runs `legatum-ui-reviewer` at 1000×600 and 1440×900 and, where the advisor's targets move, `legatum-advisor-reviewer`.

## Increments

| # | Increment | What the player gets | What goes |
| --- | --- | --- | --- |
| 1 | **Skateboard: strip, console, turn block** | The new frame on the map: strip with faces, fixed minimap, This turn chips, the turn block on Return. Selecting a unit or city still opens today's panels. | Top bar, leader ribbon, right sidebar, minimap relocation |
| 2 | **Unit in the console** | Unit identity and orders, move preview, forecast and promotion in the console | Left unit panel, forecast card and `placeCard.ts`, promotion modal |
| 3 | **City: console and rail** | Build list in the rail with hover detail, queue in the console, tile choices on the map | Left city panel |
| 4 | **Advisor line, slips, menu** | The advisor as one line with a ring; one slip for menus, lens and breakdowns; the pause page and Settings | Advisor card placement, menu dropdown, the five floating styles |
| 5 | **Books: Research and Victory race** | Full-page Research; one race table replacing the race panel, rivals table and score ledger | Their dialog frames |
| 6 | **Books: Empires, deal table, Cities, Army, Guide, report in the rail** | The rest of the books | Their dialog frames |
| 7 | **Plates** | Every moment on the one plate | The separate takeover components' frames |
| 8 | **Before the game** | Title, setup, people picker, multiplayer room | Seats table, picker sheet, title card |
| 9 | **Default on, old layer deleted** | The flag is removed | Every `max-height: 700px` block and the old panels' CSS |

Increments 5 to 8 do not depend on each other and can run in parallel lanes after 4.

## Time

Wall-clock, agent-driven, with review rounds as the bottleneck: increment 1 in about a day including its review; 2 and 3 about a day each; 4 half a day; 5 to 8 in parallel, about two days together; 9 half a day. About six days end to end if each increment's review and peer merge turn around the same day, so around 2026-12-22 from an approval on 2026-12-16. The phone shell (PR 2017) touches `GameScreen` and `MapCanvas` too; increment 1 should land after it or be rebased on it.

## Risks

- **The race leaves the sidebar.** Pillar 4 is carried by the faces in the strip. If playtests show players stop tracking the race, the fallback is a slim always-on race column at 1440 px and wider only.
- **The forecast in the console is far from the target.** The eye travels from the target to the foot of the window. The damage tag stays on the target to cover the glance; the playtest should check that the console forecast is read before attacking.
- **A 284 px rail at 1000 px.** City selected leaves 56% clear, one point over the floor. Anything added to the rail's width breaks it.
- **Hover detail.** The build list leans on hover for numbers. Keyboard users get the same slip for the focused row.
