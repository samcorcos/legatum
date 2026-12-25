# The camera left before the damage number was read

Date: 2026-12-24
Issue: #2428 (UI review of #3007).

- **What happened:** while your fights play one at a time, a fight held the stage until 0.4 to 0.5 s after its last blow. Its damage figure appears with that blow and is meant to show for at least 0.9 s, but the camera was already leaving for the next fight.
- **Measured:** on turns played on from the fixture saves (9 queues of two or three fights, 11 figures), the last figure had a median of 0.4 s before the next fight took the stage; 10 of 11 had less than 0.9 s. Now all 11 have 0.9 s, and the median queue went from 3.5 s to 4.0 s.
- **Fix:** `beatGaps` (`beat_gaps` in Rust) spends what is left of the 8 s budget on waiting for the figure. A turn whose fights already fill the budget plays as before.
- **Rule:** a minimum time on show is only kept if the camera stays too. When a mark on the map has one, check what moves the view.
