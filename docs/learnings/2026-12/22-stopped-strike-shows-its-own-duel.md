# 2026-12-22: a stopped air strike's forecast showed a fight that never happens

Issue 2519. `forecast_air_strike` describes a strike that lands, and hangs the duel with the Air Defence beside it in
`air_defence`. Code that read the landing figures without checking `air_defence` first told the player things that
won't happen:

- the card, the phone's strip and "Why?" showed the Bomber's strength against the city, not against the Air Defence;
- a strike on a city at 0 health promised "Kills 1 population" (web only), although it is stopped.

The core keeps both on purpose: the clients drop `air_defence` when another of your strikes meets it first, and then
need the landing figures. So the web now settles it once, in `warForecast` (`app/src/map/targetTags.ts`): a stopped
strike loses its `bombard` and `spill`, a passing one is marked `air_defence_spent`. Read strengths from
`forecastModel(...).strengths`, never from `attacker_strength` and `defender_strength`.

An ordered aircraft has no forecast on screen, and a later order can change its result, so its status line carries it.
