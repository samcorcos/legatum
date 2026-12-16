# Desktop-native UI: zero-base design

The design (issue 2018). The build follows [03-plan.md](03-plan.md) in `app/src/desktop/`, behind `?desk=1` until it is the default.

The desktop UI grew one panel and one dialog at a time. This is a redesign from a blank sheet for a mouse, a keyboard and a 1000×600 window, staying close to what Civ and Humankind players expect.

| File | What |
| --- | --- |
| [01-teardown.md](01-teardown.md) | What the current desktop costs, measured, and why |
| [02-spec.md](02-spec.md) | The design: laws, budget, kit, every surface |
| [03-plan.md](03-plan.md) | Nine playable increments and what each deletes |
| [prototype/variants.html](prototype/variants.html) | Four layouts compared on the same game state |
| [prototype/index.html](prototype/index.html) | The chosen design (D), 31 screens |

## The four layouts

All drawn at 1000×600 over captures of the live map, in three states (turn, unit selected, city selected). Clear map, measured from the mock:

| | Turn | Unit | City | |
| --- | --- | --- | --- | --- |
| **D. Console with a build rail** | 77% | 77% | 56% | Chosen (maintainer, 2026-12-16) |
| A. Civ frame: bars and docked panels | 81% | 76% | 62% | Familiar, but four separate places to look |
| B. Console: one bar along the foot | 77% | 77% | 65% | Build choices as a shelf of cards is cramped for 20+ items |
| C. Floating instruments, no bars | 88% | 82% | 78% | Most map, but controls over terrain read poorly and nothing has an edge to sit on |
| Today | 56% | 28% | 28% | |

D is B's console (minimap, selection, turn button in the Civ positions) with A's list down the right edge for the one job that needs a list. The maintainer chose D on 2026-12-16 (`docs/design/decisions/2026-12/16-desktop-console-with-build-rail.md`); the spec and prototype are written for D.

## The design in five lines

1. The map is the board; controls sit on the window's edges.
2. Three fixed places: strip, console, rail. Nothing moves when something opens.
3. A selection is in the console, a list is in the rail, anything bigger is a full page. No dialogs over a dimmed map.
4. Hover explains, click commits, every control shows its key.
5. One primary, bottom right, on Return.

## Looking at the prototype

```bash
python3 -m http.server 8378 --bind 127.0.0.1
```

from the repository root (fonts load from `app/node_modules`, so run `npm ci` in `app/` first), then open `http://127.0.0.1:8378/docs/design/desktop-native/prototype/index.html`. Add `?size=1440` for 1440×900 and `?only=<id>` for one frame.

`node docs/design/desktop-native/prototype/shots.mjs <out-dir> [index.html|variants.html] [1000|1440]` screenshots every frame and prints clear-map numbers, broken images and anything outside its frame.

## Limits

- Static mock. No interaction, no hover, no real game state behind the chrome. Clear-map numbers are from the mock's rectangles, not from the running game.
- Map backgrounds are captures of the live map with the HUD hidden; overlays drawn on them (routes, priced tiles) are placed for 1000×600 only and hidden at 1440.
- At 1440×900 the books are the 1000 px layout with more air; their wide layouts are described in the spec, not drawn.
- Not drawn: the multiplayer game list, load pickers, post-game report, observer playback, peace talks, great works (spec section 13).
- Three books have no shortcut letter yet (spec section 11).
