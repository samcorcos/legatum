# A stopped air strike's forecast still carries its damage (2026-12-22, #2489)

`forecast_air_strike` fills `expected_damage_to_defender`, `defender_hp` and `win_chance` as if the strike landed, and
says in `air_defence` that it does not. Reading the damage alone put a defended city first in the target list (web and
native), pre-chose it on the native air page, and drew its health falling on the native
aimed strike's card.

- **Read `air_defence` before any other number of an air forecast.** Target lists sort a stopped strike last.
- **What the filled button does is decided in Rust** (`AirPage::best`), where a test can hold it, not in Swift.
- **Online, suggest nothing that depends on a forecast.** The answer lands after the page is drawn, and the button
  would change under the player's thumb.

Tests: `a_strike_an_air_defence_stops_is_never_the_suggested_one` in `crates/native/src/air.rs`, and "a strike an Air
Defence stops comes after every strike that can land" in `app/src/airWing.test.ts`.
