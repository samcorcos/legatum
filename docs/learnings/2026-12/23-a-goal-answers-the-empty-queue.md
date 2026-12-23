# A research goal answers the empty queue (2026-12-23)

The turn button, the advisor and the web app's research chips each asked "is the queue empty?" and told the player to choose a
technology, even with a research goal set, when the core was about to fill the queue itself
(`rules::cities::follow_research_goal`). They now ask one shared question, "is research chosen?"
(`orders.ts::researchChosen`, `plan.rs::research_chosen`), which counts a goal not yet known. The native
iPhone top bar does not ask it yet (`TopBar.swift`). The tests end the turn and
compare: the player is asked exactly when the core would research nothing. A prompt for something the engine fills in by
itself needs a test against the engine, not against the order list.
