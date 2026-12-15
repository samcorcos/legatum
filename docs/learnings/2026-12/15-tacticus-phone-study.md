# Mobile-native phone UI study: Warhammer 40,000: Tacticus vs. Legatum (2026-12-15)

Study behind `#1911` (`docs/design/decisions/2026-12/15-phone-ui-mobile-native.md`) and the rewritten Phone layout rules in `.claude/skills/legatum-ui/SKILL.md`.

## Live baseline measurements (`390×664`, iPhone 13 CSS viewport)

Measuring the shipped phone build on Turn 1 at `390×664` showed why it felt like a desktop game squeezed onto a phone rather than a mobile-native hex game:

| Screen | Unobstructed map (before) | What consumed the viewport | Floating Atlas HUD floor |
| --- | --- | --- | --- |
| **Map Turn** | **45%** | `44 px` top bar + `44 px` full-width VP strip + `199 px` Advisor card + `54 px` bottom turn dock | **≥ 70%** |
| **Unit Selected** | **44%** | Top bar + VP strip + `199 px` Advisor card + short unit sheet with `3 px` `--gilt` brass border and `36 px` drag handle stacked *above* the `54 px` turn dock | **≥ 65%** |
| **City Build** | **15%** | Top bar + VP strip + Advisor card + tall opaque city drawer stacked above the turn dock, clipping the capital's banner | **≥ 50%** |

## Hands-on study of *Warhammer 40,000: Tacticus*

We played *Tacticus* on mobile across Battles 1–7, character upgrades, missions, the campaign map, and `Find → Go` flows, separating **feel and layout** (what to adopt) from **art direction** (what to leave behind):

- **Battlefield owns the screen (>85% clear):** chrome floats at the top and bottom edges; there is no second persistent strip under the top bar and no double-stacked bottom bar when a unit is selected.
- **Zero separate onboarding wall:** play drops straight onto the live hex map with no "advisor will guide you" modal; each mechanic is introduced in a single short line on the turn it first matters.
- **One unmistakable primary action:** one bold CTA per state; utility actions stay quiet so the map target or commit action is never drowned out.
- **Direct on-hex feedback & confirmation:** reachable hexes, attack previews, tap-again confirmation, and ready vs. acted unit contrast read directly on the map without opening a prose card.
- **Art-forward, icon+number density with tap-to-explain:** cards lead with unit/item artwork and compact icon+number badges (cost, turns, effect) instead of paragraphs; tapping opens full detail, and blocked prerequisites point forward instead of dead-ending.
- **Tactile native feel:** 1-frame press response, consequence-weighted haptics, brisk spring/slide transitions (`120–320 ms`), and every primary action inside the lower-third thumb zone.

## What Legatum adopts (Direction 1: Floating Atlas HUD)

1. **Measurable clear-map floors (`390×664`, to be enforced in `e2e/phone-turn-one.spec.ts` by the first implementation PR):** Map Turn `≥ 70%`, Unit Selected `≥ 65%`, City Build `≥ 50%`.
2. **Four structural cuts to hit those floors:**
   - Fold the `44 px` full-width VP strip into a compact tappable race pill inside the `44 px` top bar that keeps the victory race visible at a glance — your VP plus the leader's (e.g. `★ 3 · lead 5/10` with the leader's mark when another empire leads, or `★ 5/10` when you lead; during a live victory hold, show the leading empire's mark and remaining turns in place of its score, keeping the full `VpPips` race sheet on tap and the spoken countdown from `VpTrack.tsx:211–218`; saves `50 px` on every screen).
   - Replace the `199 px` Advisor card with a single-line `40 px` floating toast (`×` dismiss; `Turn off` lives in Settings).
   - Remove the `3 px` brass sheet top border (`--gilt`) and `36 px` drag-handle chrome on short selection trays.
   - Have compact unit and city selection trays **replace** the `54 px` turn dock while selected (tap `×` or the map to return to `This turn` / `Next: …`).
3. **Icon-heavy Floating Build Tray:** selecting a city opens a compact (`≤ 200 px`) floating horizontal card tray over the map's foot with city name + inline yield icons and numbers (`Amounts`) and swipeable art-forward build cards. Tapping a card opens a clean Atlas detail sheet/modal with full stats, plain-language effect, `Build`, `+ Queue`, and `Buy <N> Gold`; `All builds & Buy ↗` opens the full categorized city build modal.
4. **Native game feel (`premium-mobile-feel`):** 1-frame press feedback + haptics (`feel.select()`, `feel.commit()`, `feel.turnResolved()`), `120–320 ms` spring/slide motion respecting `prefers-reduced-motion`, icon+number density with tap-to-explain popovers, and one-handed thumb-zone primaries.

## Why the look stays 100% Atlas

We borrow *Tacticus*'s spatial discipline and tactile feel, never its visual language. Legatum's phone UI stays strictly Atlas: parchment/paper surfaces, fine hairlines, ink for primary/selected/focus, accent red for cost/danger/war, every color from `app/src/brand/tokens.css`, and zero brass borders, glows, or dark sci-fi bevels on ordinary screens.
