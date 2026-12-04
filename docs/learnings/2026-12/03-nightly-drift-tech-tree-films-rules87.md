## 2026-12-03: The nightly suite drifted again, and why the strings gate missed it

The nightly full Playwright run failed on 2026-12-02 and 2026-12-03 with about 60 failing tests (#783). Pull requests run only the smoke subset, so the drift collected for two days. Most failures were stale specs after deliberate changes; two were real layout regressions, left failing and reported in the pull request rather than loosened.

What changed under the specs, and how each now reads:

- **Branching tech tree (#642, #550).** Iron Working needs only Bronze Working, so it is open from the start alongside the Ancient choices. Counts of `.tree-node.available` went up, and the free-tech picker (which now uses the engine's `free_techs.choices`) offers all of a 3-technology grant at once.
- **Click queues (#740).** Clicking a card queues it, so a spec that clicks every card of an era leaves none `available` afterwards. Read the available cards before walking the era.
- **Films in front of screens (#477).** A new game opens with a film and then the people's introduction; the end of a game opens with a victory or defeat film before the reveal. Specs that open these screens skip the film first (`skipEndFilm`, and the online spec's `begin`). Specs with their own Vite dev server and the base Playwright `test` never get `skipPeopleIntro` from `fixtures.ts`, so they add it themselves.
- **Rules 87 numbers.** City upkeep (5 free cities, cap 5) and +2 bonus-resource improvements changed quoted forecasts.
- **The full-screen faction picker** has no backdrop left to click.
- **The autosave lands after the turn number changes.** Poll the save (`expect.poll`) rather than reading it once.

Why `tools/gates/e2e-strings.py` caught none of it: it looks only for string literals a branch removes from `app/src`. These failures came from engine numbers (Rust), from new screens placed in front of old ones, from counts, and from template strings whose removed pieces are shorter than the gate's 6-character minimum (`Queue ${name}` became `Queue ${theName(name)}`). A change to a rule or a flow still needs the nightly, or a local run of the specs that open that screen.

Running these locally in the cloud sandbox: the cinematics host is unreachable, so film requests fail and the console-error fixture fails the test. A local-only route to a stub video (kept out of the commit) is enough to run the film paths; the stub must be longer than the test takes, or the film ends by itself before Skip is clicked.
