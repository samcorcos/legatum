## 2026-12-28: The jet bombers, measured from three-view drawings (#3745)

- **Draw in feet and let the build check itself.** `jet_bomber.py` and `stealth_bomber.py` work in the real aircraft's own feet, and `bomber_kit.check` measures the finished parts against `jet_bomber.json` and `stealth_bomber.json` (each size within 5% of itself, each place within 5% of its distance or 0.25% of the length). A dimensioned factory drawing gives sweep, chords and pod stations outright. Shaping by eye had made the bomber's body nearly twice too wide, and swept the flying wing 49 degrees instead of 35.
- **A slender real shape does not get lost.** At 1.25x the long thin wings and the shadow say more than the fat body did.
- **Bones of its own need hardly any renderer change.** An aircraft's pack with an `idle` clip skips `flight::prepare`. Keep its row in `FLEET` all the same: `flight::flies` reads it, and without it the piece asks for 4 frames a second from so far off that nobody could see it lean.
- **What must vanish shrinks to nothing between two rows.** A bomb goes on into the stone before it does, or it is seen to shrink in the air. It returns to its bay at no size, then grows there.
- **Choose camouflage by its shares.** One random pattern left a whole wing tan. Try a few hundred seeds and keep the one whose three coats come nearest to even on each wing half and on the body.
- **Follow a clip from the event to the screen before saying that a player sees it.** The bench plays clips on its own. The strike and the fall of an aircraft reach the game through `airFlights.ts` (#3767).
- The earlier Stealth Bomber's stand had holes in its foot. Both bombers now take the Jet Bomber's.
