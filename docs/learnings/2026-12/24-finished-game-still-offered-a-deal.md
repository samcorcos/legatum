## 2026-12-24: The iPhone still offered a deal after the game ended

- **What happened.** On a finished map a met empire's page kept Make a deal as its filled button and Give Gold usable, and said "The game has ended" under every offer and War. Make a deal still opened the deal table, and any order from it was refused.
- **Cause.** The engine blocks every diplomatic action it lists once a game is finished, but `deals.rs::propose_action` makes up the Trade offer itself, and `can_gift_to` never asks. A block in the engine's list doesn't reach what the client adds.
- **Fix.** `rivals.rs::empire_page` leaves out everything to order when `view.finished`, as the web's `EmpirePage` does with `live`. The test plays two saves with deals on, and puts the end plate away first: until then no page opens.
