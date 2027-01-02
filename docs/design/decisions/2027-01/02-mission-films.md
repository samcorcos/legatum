# Flagship missions may play a historical film when begun (2027-01-02)

Issue [#5330](https://github.com/samcorcos/legatum/issues/5330). Companions the mission-card history layout decision in [02-mission-card-history.md](02-mission-card-history.md) (PR #5359).

**Problem (maintainer).** Beginning a mission gave only a one-line notice. The maintainer asked for flagship missions to carry their historical weight—starting with a pilot film for the Mongols’ *Avenge the envoys* made with Gemini Omni in Google Flow—and left timing and rollout to our judgment.

**Design review (Claude Opus 5.6, *Proceed with changes*):**

- **No Dispatch modal for missions without a film.** The player has just read the mission card, and `VpTakeover` celebrates completion with the painting, prize and history. With no film, a failed load, reduced motion, or Map animations off, return straight to the map. This is a deliberate exception to first-unit intros (`UnitIntro`), which keep a still card.
- **Play on `MissionBegun` when the turn resolves, never on the click.** Wired into the existing moment queue (`missionBegunMoments` in `app/src/celebrate/missionFilmModel.ts`, `MissionFilm.tsx`) so moves of an active mission, undone or refused orders, teammates, observers and reloads never trigger a film. Seen state is tracked in `localStorage` per game scope (`currentFilmScope()`) and seat, so stopping and beginning again or reloading never replays it. Early `Return` presses inside `FILM_SETTLE_MS` do not close a `FilmScene` even while loading, so the `Return` that ended the turn never skips the film.
- **Caption says what the film shows.** For `missions/mongols-2-2` (*Avenge the envoys*): kicker *Otrar, 1218*, title *The khan’s merchants were murdered*, line *The shah then executed the khan’s envoy. In the war that followed, Mongol armies massacred people in Merv and Nishapur.* Never claim that a rival in the match killed your envoys.
- **One pilot first; no "Watch film" button yet.** Judge this film in play before making more mission films or adding a replay control.

**Where the pilot film departs from the adopted plan.** Item 4 of the adopted plan described a caravan inside Otrar’s walls with guards leading the camels away and no flags. The shipped single-take film (`missions/mongols-2-2`) instead opens directly outside Otrar’s sun-baked mud-brick gate beside the halted camels, overturned trade chests and silk bolts, with plain unadorned dark-crimson spear pennants carried by the garrison guards, before panning smoothly to follow a lone Mongol rider galloping away across the twilight steppe.
