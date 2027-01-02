# 2027-01-02: Byzantium's bought cities count for Take missions

Issue [#5379](https://github.com/samcorcos/legatum/issues/5379). Amends point 3 and point 1 of [`2026-12/30-missions-need-a-fight.md`](../2026-12/30-missions-need-a-fight.md).

**What the maintainer said (2027-01-02):** While playing Byzantium on *Drive out your hireling*, buying Germany's named river city with Buy a city cancelled the mission because the city became Byzantium's without a capture. The maintainer judged this a bug: "taking control of a city is the same thing as buying a city. That's Byzantium's special thing."

## Decided

1. **Buying a named rival city counts for `Deed::Take` when the terms are `Taken`, `Hold(n)`, or `Keep`.**
   - From the turn after the mission begins, `Event::CityBought` from the named owner satisfies `Taken` and `Keep` on that turn, and begins the `Hold(n)` countdown (the purchase turn counts as turn 1, matching capture).
   - **Start-turn rule unchanged:** buying a named city on the same turn the mission begins does not count and drops the target (`Retarget::Missed`), so the rival still gets one turn to see the mission and respond (declare War, fortify, or move guards).
   - **Exclusions:** buying does not count for `Terms::Return` or `Terms::Triumph` (which require a War and a Peace settlement), does not apply to `Deed::Concession` (which explicitly requires fighting and returning a city in Peace), and does not bypass an unclosed `Deed::Ring`.
2. **One purchase pays for one mission only.**
   - When Byzantium buys a city that is credited to an active `Take` mission (for example, *Climb in by night* alongside *Buy back the hill town*), the purchase counts only for the `Take` mission and does not also increment `Deed::Buy`.
3. **Byzantium's combat-mission count drops from 7 to 4, while peaceful victory stays closed.**
   - Because *Win back Carthage*, *Drive out your hireling*, and *Climb in by night* can now be completed with Gold instead of War, Byzantium has 4 missions that strictly require combat (*Break the great siege*, *Hold the Danube fort*, *Settle for a share*, *Throw them off the pass*) rather than 7.
   - All other 12 peoples keep the strict minimum of 7 combat-required missions (`no_empire_wins_without_a_fight` and `FIGHTS` keep `>= 7` for every non-Byzantine faction and check Byzantium's exact 4-mission exception).
   - Byzantium's three buyable `Take` missions keep their unit prizes, because they remain conquest missions that can also be won by War and because Byzantium's signature mechanic is substituting Gold for conquest on bordering non-capital cities.
   - **No peaceful win is opened:** the global battle gate in [`2026-12/30-every-win-needs-a-fight.md`](../2026-12/30-every-win-needs-a-fight.md) (#4191) still blocks every victory condition (VP countdown, capitals, turn limit, last team standing) until the team has fought a rival empire in actual combat. Buying multiple cities also escalates in cost by +50% per prior purchase, requires bordering non-capital cities at Peace, and pays the Gold directly to the seller.
4. **Owned-city hold recovery:** when a bought city (or a held `Aim::Lost` city) is occupied before `Hold(n)` finishes, its hold resets and `owner` updates to the occupier so the empire can drive them out and restart the hold; if the legal owner changes away from the player (such as the seller retaking and keeping the city in Peace), `Target::own` clears so the city stays named as a rival target instead of dropping as `Changed`.
