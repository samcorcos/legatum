# Native city page and turn report: where the numbers come from (2026-12-21)

- **A city's yields after a production change are not `detail.yields`.** A city's worked tiles follow its build
  (`economy::auto_focus`), so the web phone (`cityCards.ts::cityStats`) reads the new build's
  `ProductionOption.yields`, or `idle_yields` when the plan is emptied, once the turn's orders change the build.
  The native page does the same through `legatum_client::city::planned_yields`, which, like the TypeScript, only
  switches when the plan edits the city (`Plan::production_edited`) and the head differs from `producing`.
- **Food is shown after eating.** `CityYields.sources` hold what the city makes; the 2 Food each population eats
  (`data::FOOD_PER_POP`) is not a source. The page adds it as a last "Eaten by N population" part, so the parts
  still add up to the figure shown (the test `every_yield_on_the_city_page_adds_up` holds every yield to that, and
  Egypt's Production, which is surplus Food, has no parts).
- **The web's turn report is 2,500 lines of TypeScript (`format.ts`, 113 event cases).** The native report
  (`crates/native/src/report.rs`) ports only the events that concern the player and a few notable public ones; the
  end-of-turn summary is now its first four lines, so the two never disagree. Porting the rest (deals, campaigns,
  movement, combined assaults) is open work; until then the classic screens' report is the complete one.
- **Selecting your city opens its page in the session, not in Swift.** `ClientSession::select` sets the page, so a
  map tap, `select_city` and `open_city` all agree, and a map tap while a page is open only closes it (as a tap with
  a picker open only closes the picker): no order is ever given from under a page.
- **A page over the map must hide the map from VoiceOver.** SwiftUI keeps every view under an opaque page in the
  accessibility tree, so the map, the top bar and the turn button stayed reachable behind the city page (UI review
  of #2347). `GameView` hides the map layer with `.accessibilityHidden(pageOpen)` and `PageFrame` carries `.isModal`.
- **Rules now in the legatum-ui "Native page kit" bullet** (UI review of #2347, round 2):
  every native meter shows its number beside it (the `Meter` is hidden from VoiceOver, so the text is its only
  value); the shared `PageFrame` title wraps to two lines ("Choose what Constantinople builds" at 320 pt); a native
  health meter uses the graded health colour (`Atlas.health`, the web's `theme.ts::healthColor`).
- **Follow-up for the web report:** the native report names broken Walls after their owner ("You broke Bern's Alpine
  Redoubt"); `app/src/format.ts` still says "Walls" for every people.
- **The growth countdown must follow the planned build too** (peer review of #2347). `turns_to_grow` and
  `turns_to_starve` in the view are counted for the build the city had at the start of the turn; after a change in
  the picker the page counts them again from the new build's yields (`legatum_client::city::growth_forecast`, the
  view's own rule), so Egypt switched from Grow to a unit stops promising growth (the Nile turns the surplus into the
  unit). An empire paying an Inca Tribute in Food grows nothing: that is public on its summary (`food_tribute`), so
  the forecast reads it rather than guessing from a missing countdown.
