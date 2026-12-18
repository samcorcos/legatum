# Every phone gets the phone-native shell

**Date:** 2026-12-17 (issue 2178, increment 9 of `docs/design/phone-native/03-plan.md`)

**Decision:** Every window under 700 px wide gets the phone-native layer (`app/src/mobile/`), from the title to the end of the game. This holds on the web and in the iPhone app alike. The older phone layout is deleted, along with the flag that chose between the two layouts. It was on in the iPhone app and opt-in on the web through a query parameter and a stored setting, and nothing reads either one any more.

**Why:** the zero-base decision of 2026-12-15 (`15-phone-native-zero-base.md`) planned this as the last step, once increments 1 to 8 had rebuilt every phone screen. Two phone layouts meant every change was made and checked twice, and a player who opened the game in a phone browser without the flag still got the layout the maintainer had rejected as "desktop web components squeezed into a phone".

**What it means in the code:**
- `App.tsx` is the one place that asks whether the window is phone-sized (`platform/phone.ts`). It passes `phone` down as a prop. `mobile/boundary.test.ts` pins two things: no `max-width: 699px` or `700px` in any stylesheet, and `App.tsx` as the only caller.
- The screens before the map that are not phone pages of their own (the title, a seat in a running online game, loading, the crash card) style themselves from `<html class="m-phone">` (`mobile/pregame/beforeMap.css`). Phone rules for the takeovers the shell still mounts are scoped to `.mobile-game`.
- An AI vs AI game, and an eliminated player's spectator view, get the shell too, with a playback bar where the command cluster stands (02-spec, "Watching a game"). Recording a timelapse, the clean map and fit-world stay desktop tools.

**Not changed:** the desktop UI, and the desktop frame lane (`app/src/desktop/`). Its rail still uses the turn details from `SeatBar`'s `phoneDetails` mode, so that mode stays.
