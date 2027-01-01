## 2027-01-01: An undo carries the orders it goes back to

- “Keep going” after a stopped mission worked out the earlier orders from what was left. That failed twice (#5028): first a build the landmark had replaced, then the landmark itself once its queue had been edited.
- The stop order now carries the orders it was given over (`undo`). The engine skips the field, and a save keeps it. To undo, the app stops those orders again, so it knows exactly what the stop changed, and takes back only that. Edits made since stay.
- An online host parses orders into the engine's own type, so a guest who reloads gets them back without `undo`. Only what the turn began with is then given back.
- A test that walks through begin, move, stop, edit and undo at random over real turns found two more cases in its first runs: the order of two untouched cities' builds, and a build the mission had moved up. Write that kind of test when undo fails a second time.
