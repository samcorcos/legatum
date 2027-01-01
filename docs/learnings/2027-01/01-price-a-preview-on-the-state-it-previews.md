## 2027-01-01: A preview of something not yet allowed is priced on the state that allows it

- The view now shows a mission's landmark on the turn its mission begins (#5028), from a copy of the state with the mission begun (`missions::with_great_deed`, `PlayerView::deed_preview`).
- The option list came from that copy, but its Gold price was first asked of the real state. There the landmark is not legal yet, so `buy_cost_for_legal_with_cost` hit its `debug_assert!(can_produce)` and four core tests panicked. A release build would have shown a price for something the engine calls illegal.
- Legality, price and blocker for one option all read the same state (the `legal` argument in `view.rs::city_detail`).
- A browser test for a people's own landmark must leave that landmark's mission undone. `openMissionGame` with the first mission of each Age marked done left no preview, because the Yam Relay Station and the Royal Tomb are both the first mission of their Age.
