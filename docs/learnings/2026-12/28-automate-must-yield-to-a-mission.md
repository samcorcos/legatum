# Two planners for one city: Automate kept replacing a mission's project

2026-12-28 · [Issue #3520](https://github.com/samcorcos/legatum/issues/3520)

- **Cause.** Automate treats any project as idle time and replaces it at each Ready. A mission's `Work` deed is a project, so an automated city never finished one. It happened from the turn the mission began, because the planner reads the view from before the order.
- **Fix.** `wasm/src/lib.rs::mission_work` reads the mission's next item with this turn's orders laid over it, and Automate leaves that city alone. Skipping alone is not enough: a Gold project Automate chose earlier never ends, so it must hand over (`last_auto_pick` tells it from the player's own).
- **Lesson.** Projects never finish. Anything that says "then it goes back to…", or skips a busy city, must ask what happens when the city is running a project. Tests: `a_mission_works_ahead_of_automate_and_gives_the_city_back`, `a_mission_takes_over_from_automates_project_and_not_from_the_players`.
