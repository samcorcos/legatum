## 2026-12-30: Rome founded cities with soldiers it still needed

From #4348: 12 traced six-player Hard games, the same seeds before and after.

- **The victor was used up.** "Walk home in triumph" waits for the unit that took the city. Founding runs before the army's orders, so a full-health victor was sent to a city site and never reached Rome. He now stays a soldier until the mission is done.
- **Everyone could leave a named city at once.** In seed 950103 two healthy veterans left Lucerne together while it stood at 0 HP. A healthy veteran within 2 hexes of an open city at 60 HP or less now stays when a mission names that city.
- **The siege check counted soldiers who were leaving.** Each veteran was checked as if all the others stayed, including those already founding or retreating that turn. A test shows this gap; no traced game shows it on its own.
- **Lesson:** when units are given away one at a time, each check must count what earlier checks in the same turn gave away.
- **Lesson:** a test can pass before the fix for another reason. The army-size floor was holding the second veteran back. Remove the line and see the test fail.
