# Some event text is part of the state hash (2026-12-25)

- **Rewording an engine string can break replays.** `Event::EraObjectiveScored.objective` is copied into `Chronicle::Objective`, which lives in `GameState::history`, and `GameState::hash` covers it. Adding a comma to a card's price there ("1,400") would have failed every tape that scored such a card. Before calling an engine change text-only, follow the string from the event through `history.rs`. Players read `Objective::printed`; the history records `Objective::describe` (#3223).
