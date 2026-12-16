# Phone-native redesign (issue 2008)

A zero-base design of every Legatum phone screen, approved on 2026-12-15 (`docs/design/decisions/2026-12/15-phone-native-zero-base.md`). It is built in the increments of `03-plan.md`.

| File | What it is |
| --- | --- |
| `01-teardown.md` | What reads as an adapted web app on each current phone screen, and why |
| `02-spec.md` | The design: laws, kit, pixel budgets, every screen, the `app/src/mobile/` architecture, the six decisions it settled |
| `03-plan.md` | Nine increments, most visible first, with the rules that stop a slide back into desktop CSS |
| `04-audit.md` | 2026-12-16 tour of every phone screen after increment 1: what still reads as desktop, by screen, and the order of fixes |
| `prototype/index.html` | All 36 screens as a static HTML/CSS mock, at 390×664 and 320×568 |
| `shots/` | Contact sheets of the prototype at both sizes. Generated locally and not committed (`.gitignore`) |

## Open the prototype

It loads art from `app/src/assets/` and fonts from `app/node_modules/@fontsource/`, so serve the repository root (opening the file directly leaves the icons blank):

```bash
python3 -m http.server 8377 --bind 127.0.0.1
```

Then open `http://127.0.0.1:8377/docs/design/phone-native/prototype/index.html`.

- `?w=320` shows every screen at 320×568.
- `?only=<id>` shows one screen at the top left with no chrome, for a phone-sized window or a screenshot (ids: `title setup picker mp room hud hud-hold hud-end toast unit move targets forecast siege air strike promote city build buytile citypage thisturn report research race ledger empire deal offer war wonder age menu settings victory defeat`).
- Each map screen prints its measured clear-map share under it.

`prototype/shots.mjs <out-dir>` screenshots every screen at both sizes with the app's Playwright and reports broken images and elements that leave the frame.

## What the mock is and is not

- The map backgrounds in `prototype/maps/` are captures of the live game from checked-in saves with the HUD hidden. The marks on them (damage tags, confirm marks, reach) are drawn by the mock to show the design.
- Numbers, names and offers are sample content. Rules text follows `legatum-rules` as far as the mock needs; it was not checked line by line.
- Action icons that the game has no art for yet (strike, recon, rebase, layers, map) are line placeholders and need a `legatum-art` pass.
