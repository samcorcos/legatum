# Mission cards lead with history, and flagship missions may play a film when begun (2027-01-02)

Issue [#5330](https://github.com/samcorcos/legatum/issues/5330).

**Problem (maintainer).** Mission cards read like buttons on a checklist. The historical story sat at the very bottom of the card, and beginning a mission gave only a one-line notice. He asked for missions to carry their real historical weight—starting with a pilot film for the Mongols’ *Avenge the envoys* made with Gemini Omni in Google Flow—and left timing and rollout to our judgment.

**Design review (Claude Opus 5.6, *Proceed with changes*):**

- **Move history up on tall mission cards without hiding the task.** On cards taller than 730 px (`MissionCard.tsx`, `missions.css`), `text.history` sits directly under `why` and above the prize in a distinct framed italic style. On shorter cards (`max-height: 730px`, such as 1000×600 and 1280×720), history stays below the deeds so "What to do" and the first deed stay visible without scrolling, while the card painting still hides at `max-height: 560px`.
- **No Dispatch modal for missions without a film.** The player has just read the mission card, and `VpTakeover` celebrates completion with the painting, prize and history. With no film, a failed load, reduced motion, or Map animations off, return straight to the map. This is a deliberate exception to first-unit intros (`UnitIntro`), which keep a still card.
- **Play on `MissionBegun` when the turn resolves, never on the click.** Wired into the existing moment queue (`missionBegunMoments` in `app/src/celebrate/missionFilmModel.ts`, `MissionFilm.tsx`) so moves of an active mission, undone or refused orders, teammates, observers and reloads never trigger a film. Seen state is tracked per game scope (`currentFilmScope()`) and seat, so stopping and beginning again never replays it. Early `Return` presses inside `FILM_SETTLE_MS` do not close a scene even while loading, so the `Return` that ended the turn never skips the film.
- **Caption says what the film shows.** For `missions/mongols-2-2` (*Avenge the envoys*): kicker *Otrar, 1218*, title *The khan’s merchants were murdered*, line *The shah then executed the khan’s envoy. In the war that followed, Mongol armies massacred people in Merv and Nishapur.* Never claim that a rival in the match killed your envoys.
- **One pilot first; no "Watch film" button yet.** Judge this film in play before making more mission films or adding a replay control.
