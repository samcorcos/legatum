## 2026-12-17: Online games on a phone shell need a resize in e2e, and the desktop away banner breaks there

- `e2e/phone-turn-extras.spec.ts` (issue 2136) plays a two-player relay game in the phone shell. Starting the host at 390 wide put it on the old phone title, which has no online lobby the helpers know. What works: set `localStorage['legatum.mobile-shell'] = '1'`, start the host and guest at 1440x900 with the usual `startOnline` helpers, then `setViewportSize({width: 390, height: 664})`; the shell takes over the running game.
- The desktop `.away-banner` in `GameScreen.tsx` has no phone rules: in the shell it was squeezed into a narrow column over the map. The shell now hides it and shows an away plaque on the supply rail (`mobile/sheets/TurnExtras.tsx::AwayPlaque`).
- `Plate` renders `data-ready="true"`, not an empty attribute: assert `toHaveAttribute('data-ready', 'true')`.
- A class on a phone row button needs `:root` plus two classes to beat the touch floor (`:root :is(button, …)` is (0,3,1)); `:root .m-row .m-away` is only (0,3,0) and still grows to 44 px.
