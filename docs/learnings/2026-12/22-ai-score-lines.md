# A plain line made from an AI score term must hold for every way the term can count

2026-12-22, #2444 (Refs #2131). The labels in the AI's Alliance scoring (`crates/ai/src/diplomacy.rs`) are looser than they read. "Alliance with the leader" uses `diplomatic_target()`, which can be a conqueror and not the VP leader, so "You lead the victory race" would sometimes be false. "Wars joined by either side" also counts the AI joining your wars. Read the term's code, not its label, before writing player text for it.

`AllianceExplanation::finish` keeps at most twelve lines and folds the rest into "Other factors", so the heaviest listed term may not be the heaviest one. `app/src/diplomaticReplies.ts` gives no reason when that sum outweighs the listed term.
