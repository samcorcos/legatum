# A strike's reveal bypasses `validate_recon`

Rules 132 makes every valid air strike record an `AirRecon` reveal of its target for the next turn. The reveal is written directly (`air::record_reveal`), not by feeding the strike into `settle_recon`: `settle_recon` re-validates each order against the aircraft's hangar, so a striker shot down in its duel would have produced a spurious "Recon by aircraft N failed" event. The reveal is recorded for intercepted strikes too, and for a striker destroyed in the duel, because the strike was flown.

The AI never orders `AirRecon`; its air planner strikes any enemy listed in its `PlayerView`, and the view already includes recon sight (`visibility::add_recon_sight`). So the strike reveal reaches the AI with no AI change: a Bomber that strikes at the edge of its sight sees 2 tiles further next turn and can follow up there.
