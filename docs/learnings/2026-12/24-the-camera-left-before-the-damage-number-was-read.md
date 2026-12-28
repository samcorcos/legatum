# The camera left before the damage number was read

Date: 2026-12-24
Issue: #2428 (UI review of #3007).

- **What happened:** while your fights play one at a time, a fight held the stage only briefly after its last blow (0.4 s after a shot, 0.5 s after a melee exchange, about 0.8 s after a kill). A damage figure appears with the first blow on its tile and is meant to show for at least 0.9 s, but the camera was often already leaving for the next fight. After the last fight, a card such as Technology discovered covered the figure as early.
- **Measured:** on turns played on from the fixture saves (9 queues of two or three fights, 11 figures), the last figure had a median of 0.4 s before the next fight took the stage; 10 of 11 had less than 0.9 s. After the last fight, all 9 had less than 0.9 s before the cards. Now every one has at least 0.9 s, and the median queue went from 3.5 s to 4.4 s.
- **Fix:** `beatGaps` (`beat_gaps` in Rust) spends what is left of the 8 s budget on waiting for the figure. When the fights already fill the budget, they shorten as before. `queueEnd` (`end` in Rust) always waits for the last fight's figure.
- **Rule:** a minimum time on show is only kept if the view stays too. When a mark on the map has one, check what moves the camera and what covers the map.
