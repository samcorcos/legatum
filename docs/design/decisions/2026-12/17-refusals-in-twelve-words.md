# 2026-12-17 · Refusals in about twelve words (#2131)

A refusal (an order the engine turns down, a blocked button's reason) says what failed, then what to do, in about 12
words. It keeps any place or number the player needs to act: "Bern needs 4 population for Field Cannon (has 2).", "The
Yam Relay Station stands on unclaimed land 2 tiles E of Bern: reclaim that tile". A place is named from a city, never
as coordinates. The rest of the rule belongs in the Guide. The hard cap in code is `MAX_REFUSAL_WORDS = 16`
(`app/src/test/copyRules.ts`, where a `{}` counts as one word). `app/src/ui/copySource.test.ts` checks it against the
core's refusal strings.

Why: the longest engine refusals ran 4 to 5 lines in a notice on a 320 px phone, covering the tray they were about. The
phone rule is three lines at 320 and two at 390, never cut. This follows the board-game voice already used for cards and
tips (user, 2026-11-21): the short rule on screen, the nuance in the Guide.
