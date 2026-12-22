# Two phone styles shared the class `m-tile` (2026-12-22, #2522)

The people roster before a game (`mobile/pregame/pregame.css`) and the stat tiles in a game (`mobile/kit/mobile.css`)
both used `.m-tile`. A stylesheet stays loaded once it has loaded, and a phone's title screen preloads the setup screen
(`App.tsx`), so the roster's border and rounded box were drawn on the unit, aircraft and build figures, and the kit's
padding won on the roster.

- **It looked deliberate.** The boxes were seen in reviews; only a cost cut off at 320 px led to the cause.
- **The roster is now `m-person`,** with the values it was really drawn with written out, so it looks the same.
- **Before naming a phone class, search `app/src/mobile` for it.** A file's folder does not scope its CSS.
- **Five figures don't fit beside the painting at 320 px.** Equal shares cut off the widest one (a three-digit cost,
  "Free"), so each build tile is as wide as its figure and the last ones take a second line.

Test: "a build with five figures keeps each inside its tile" in `app/e2e/phone-city-tray.spec.ts`.
