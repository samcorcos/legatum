# Native game moments: found in Rust, queued in the session (2026-12-21)

- **The moments are found in Rust from the turn's events, not in Swift.** `crates/native/src/moments.rs` reads one
  resolved turn (the view before, the view after, the events the player saw) and returns the plates the web's
  moment lane would hold: your own new era, a new Age's score check, a world wonder you built, a wonder race lost, a
  wonder or city taken or razed, your empire's fall, and the end of the game. The session queues them and the
  snapshot carries the first (`moment`, `moments_waiting`); `dismiss_moment` puts it away, with `act` doing what its
  filled button says. Swift only draws (`NativeMoments.swift`). Smaller moments (a city founded, a technology, a
  first contact) stay in the turn report for now.
- **Sessions can be driven to every big moment in about a second.** `crates/native/tests/moments.rs` reaches the
  first Age and your own Classical era by turn 43 (researching the first technology on offer), a capture of your
  capital by a Hard neighbour on a 20x14 two-empire map by turn 53 (the game ends then: losing your last city with
  no third empire is a defeat, not a fall), your fall with a third empire alive by turn 58, and the end at a turn
  limit of 4. `GameSetup::standard` puts its first two players on one team and adds six more: give the rival its
  own team and truncate the players, or the test is a co-op game or a map too small for eight.
- **The view before the turn is needed.** A razed city is gone from the new view, so its name comes from the view
  the turn was planned from; the session keeps it across `end_turn` for this.
- **Films are named by the cinematics manifest, which the crate embeds** (`include_str!` of
  `app/src/assets/cinematics/manifest.json`): the app carries each film at `cinematics/<the URL's path>`
  (`bundle-films.mjs`), so the session sends that path and Swift plays it from the app's `public` folder. Each film
  is queued once a session, as the web plays each once.
- **The era paintings are copied for the apps under their own names** (`tools/release/app-dist.sh`,
  `terrain/eras/<era>-1280.jpg`): Vite hashes the names the web imports, as it does for the map's art.
- **Pay the price only queues the order.** The score check's filled button adds `Action::PayAgeCard { era }` to the
  turn's orders (validated like any order; a refusal is the session's notice). A Triumph (which chooses its
  veterans) and the capture cards are left to Continue: the native screens have no veteran chooser yet. The
  button shows the price ("Pay 60 Gold"), and the queued payment is a row in the one queued strip over the turn
  button (`economy::queued_traces`: "Paying Tribute at turn end", "−600 Gold", its × sends `cancel_age_payment`),
  since paying happens only when the turn ends. Its words follow the engine (rules 136 and `objectives::pay`): Gold
  is taken when the turn resolves, a Treatise takes all Science until paid (research paused), and the Inca's Food
  Tribute takes each city's surplus Food (cities don't grow). A first version drew its own plaque at the foot; after
  #2359 that doubled the foot with any other queued order and escaped the strip's fold count, so a merge with master
  must check every queued Order variant has an arm in `queued_traces`.
- **The winner is not always first by VP.** A capital or last-standing win can go to a team with fewer VP, so the end
  re-ranks with the winner 1st and the rest shifted down behind it, in the podium and in "You finished Nth".
- **A haptic in a moment's `onAppear` alone fires twice or never.** SwiftUI keeps the view when the next moment
  replaces it, so the plate keys its haptic on the moment's id (`onChange(of: id)` plus a remembered id), delays it
  120 ms so it lands after the turn's own soft tap, and a button that leaves the game (`backToTitle`, which taps
  itself) or gives an order (`Feel.after` taps for it) adds no tap of its own.
- **The web lists every tied or unknown empire by name.** Its score check said "tied 1st with an unknown empire,
  Athens, an unknown empire, Egypt and an unknown empire. Leaders: Switzerland, ..." at the first Age of a six-empire
  game; the native plate counts the unknown ones ("Athens, Egypt and 3 unknown empires") and drops the leaders
  sentence when you are among them. The web's wording is a follow-up.
