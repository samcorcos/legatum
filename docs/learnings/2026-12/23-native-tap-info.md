# A look at what is not yours is written over the player's view, and a press never orders

2026-12-23, #2729 (the native map's tile card, rival city and enemy unit trays).

- **Privacy comes from the type, not from care.** `legatum_client::look` takes `&PlayerView` and never the game state, so
  it cannot say what the view leaves out. The one trap left is a city out of sight: the view still carries its last seen
  population, strength and health with `visible: false`, and only its owner and Walls are current. The look returns
  `None` for the old figures rather than leaving the screen to hide them (`crates/native/tests/look.rs`).
- **A long press reuses the tap's planner but takes only its preview.** `map_tap` also answers with an order (a second tap
  on the same target) or a question (War at Peace). Calling it with no previous target and dropping everything but
  `MapTap::Preview` means a press can never confirm what an earlier tap armed.
- **The first tap on a rival's city used to be empty**, so a feature had grown on that gap: Byzantium's offer page opened
  straight from the map. A tap now opens the city's tray and the price is its button.
- **The view names empires you have not met.** `PlayerView` carries every player's name and people, and fogged land keeps
  its owner, so hiding what is unseen does not hide who. A blocker from the core ("You have not met AI 3") names them
  too, so a rival city shows no price or Declare War before you have met.
