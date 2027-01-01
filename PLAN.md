# Issue 4919, first step: plan, written before any run (2027-01-01)

Written by Claude (Anthropic; agent: claude)

**Play.** Every empire, including the seat a human held, is played by master's own AI (Normal, live search) at 3ae873365e. Each position runs 30 turns. A captured city counts whichever AI empire took it, so every empire in a position gives evidence. The trial's version is not used.

**Loss.** A city an empire took during the run (or held as occupied at the start), still occupied (`occupied_from` set, at war), that then goes to somebody else. Razing your own capture and giving it back in a Peace are not losses.

**Positions.** Sorted by file name within each folder and split before any run:
- Human games with aircraft: diagnose Germany (required), Athens, Egypt. Hold back Byzantium, Inca, Mongols. All files of one game stay together.
- `scenarios/war` and `scenarios/lab`: diagnose every other file, starting with the first. A lab file about the same fight as a war file (`swiss-hold-biel`, `sparta-next-door`) goes to the war file's side.
- Held-back positions are not run here. If fewer than five positions besides Germany lose a captured city, open held-back ones in file order until five do, and say so.
- I have read #4845's log, which covers some held-back positions.
- All losses on diagnosed positions at seed 0 count. Nothing is dropped by hand.

**Replays.** Replay the same game to a few turns before the loss, then change only the owner's orders. Orders come from the owner's view, and the engine's validator must accept them. Three replies: the same AI memory, and two with fresh AI memory and another seed. A control changes nothing in the same three.

**Kept.** The owner still holds the city (or owns it through Peace) five turns after the turn it was lost, in at least 2 of 3 replies. A loss whose control is kept in 2 of 3 is "not repeatable" and reported apart.

**Alternatives**, from three turns before the loss (best case, uses hindsight about when), or the turn after capture if later:
- F: Fighters in reach of the city stay on guard; up to two more rebase to an own city in reach.
- R: the two nearest free units are ordered into the city every turn, so they share damage and replace a dead garrison.
- G: aircraft, ranged and nearby melee units attack visible enemies within 4 tiles of the city.
- M: promote or upgrade the garrison when legal.
- S: at capture, the strongest unit that can also take the city that turn takes it.
- D: don't take the city for three turns.
- W: buy or build Walls. Also try to swap the garrison out.
- FRGM: F, R, G and M together.

**"Most losses could have been prevented"**: one alternative or the combination keeps more than half of the repeatable losses, and across those replies the owner does not end with fewer other cities than in the control. Worth recommending a planner change only if a single simple alternative keeps at least a third, also without other cities lost. Otherwise recommend not doing it.

**Follow-up check.** The best alternative is then run as a rule with no hindsight: from capture on, for every city that empire holds as occupied.
