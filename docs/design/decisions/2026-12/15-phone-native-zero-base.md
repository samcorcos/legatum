# The phone game is rebuilt zero-base in its own presentation layer

**Date:** 2026-12-15

**Decision:** The phone game (under 700 px wide) is rebuilt as a dedicated presentation layer, `app/src/mobile/`, designed as if the desktop UI did not exist. It shares the game state, the orders, the engine and the map renderer with desktop and nothing else: no desktop component, no desktop stylesheet, no `@media` override. The design is `docs/design/phone-native/02-spec.md`, shown screen by screen in `docs/design/phone-native/prototype/`, and built in the nine increments of `03-plan.md`.

The maintainer saw the prototype on 2026-12-15 ("this is way better. exactly what I asked for ... this feels mobile native") and, asked about the spec's six open questions, left them to the designer's judgment ("use your judgment. you understand the intent"). They are settled as the spec proposed:

1. Science per turn is not on the phone map screen. It is on the research slip and the Research page. The top row holds Gold, the race pill, the research medallion and the menu.
2. A phone has no people introduction wall. The faction picker is the introduction; `Play as …` goes to the map.
3. Research on a phone is a list by era with cards that open in place, not a sideways tree.
4. The phone Score ledger shows one empire per screen, swiped, not a comparison table.
5. On a phone, sign-in is in Settings, not on the title.
6. The spec's laws, kit and pixel budgets replace the phone rules in `legatum-ui` as each increment lands; the last increment deletes the old phone CSS and rewrites that section.

**Why:** Ten incremental phone pull requests (1906 to 1992) did not change the maintainer's verdict that the phone build is a desktop web app squeezed into a phone. The cause is structural: 73 phone media queries in 27 CSS files and 35 components that branch on `usePhoneLayout()`, against three phone-only components. Patching desktop panels cannot produce a full-bleed map with one bottom surface; a separate layer can, and a linted import boundary keeps it from sliding back.

**Limits:** Playability is proven per increment on a real phone, not by the prototype. Each increment keeps the game playable from title to victory; screens not yet rebuilt open their current phone dialogs from the new chrome. This supersedes the layout rules in `15-phone-ui-mobile-native.md` where they differ (the 44 px top bar, the 54 px turn dock); its feel and Atlas-look rules stand.

**Issue/PR:** #2008, #2015
