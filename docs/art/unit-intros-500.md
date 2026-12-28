# First-unit introductions (#500)

Approved scope: every current player-acquirable unit identity, including faction replacements; Heir was retired from the unit roster. This implementation extends the shared cinematic lifecycle and immutable R2 manifest loader landed in #477. No game rules or unit balance change.

## Delivery contract

The registry covers all 47 eligible identities; Heir is no longer in the unit roster. Missing manifest entries reveal the data-derived card immediately, without placeholder URLs or substituted faction films. [Cinematic delivery](../../app/src/assets/cinematics/R2.md) records the manifest, dated verification evidence, commands and release boundaries. Adjacent prompt records retain rejected sources, selected cuts and historical deviations.

## Behavior

The player's first successful built, bought, or upgraded matching unit after resolution produces a held introduction. A matching actual own unit must exist in the resulting view. A queued order, research unlock, enemy unit or failed acquisition does not trigger it. Keshig means the Mongols' Cataphract; another faction's Cataphract receives its own Cataphract introduction. Current capture events concern Settlers; there is no unit gift mechanic to synthesize. Introductions remain in the existing celebration queue even on a crowded turn.

Seen history travels in the optional UI-only `unitIntros` save envelope field, including autosaves and host exports. New campaigns reset it. Loading an old save baselines currently owned units without retrospective cards; old saves cannot recover a previously lost type's missing UI history. Same-game online rejoining uses the protocol game id and player, with bounded browser-local history. A host import carries its saved UI history; private guest histories are not exported by the host to another device. Blocked/cleared browser storage similarly cannot preserve a guest's lost-unit history across rejoining.

The card draws its name, role, abilities and numbers from existing unit/faction data. Keshig's card states its shoot-or-charge rule. The card's How to Play button opens the matching How to Play section; selecting a unit shows its orders. Reduced motion and Map animations off suppress optional films. With a film, the film and card are one scene (#3773): the name, picture, short rule and numbers fade in while it plays, it stops on its last clear frame, and one press of Continue ends it, with no card behind it. A press in the first 0.6 seconds is ignored. A film that breaks midway keeps the words up. The full card shows when there is no film, when the film never starts, when it is dismissed before its first frame, or after How to Play, with a short protected settling interval and Continue focus.

## Original prototype briefs (historical planning; selected outputs documented in unit prompt records)

Both films: two moving shots at most, roughly 8 seconds each; edit into a short introduction using the existing production pipeline. Match existing painted miniature costume/palette, historically grounded material and natural movement. No captions, logos, modern equipment, gore, or fake interface. Keep dialogue absent and sound restrained for the game's effects bus. These planning briefs are not claims about the selected outputs.

### Keshig — medieval Mongol guards, 13th-century steppe

Shot 1: Low travelling camera beside a small formation of Mongol guards riding across open steppe at dawn; practical layered felt, leather and lamellar equipment, composite bows and quivers, disciplined riding and warm dusty light. Film real moving riders and landscape, not a pan over a static painting. This is historically medieval despite its game's Classical research slot.

Shot 2: A closer moving view of a mounted guard drawing and releasing one composite-bow arrow toward a distant practice target while companions hold formation; resolve to a calm mounted portrait, with horse breathing, leather creak and wind. Do not depict a firing-and-charge combination as a single game action. The introduction card explains that each turn chooses a shot or a charge, never both, and a shot neither moves nor captures a city.

### Musketman — Renaissance early firearm formation

Shot 1: Slow lateral track along a small Renaissance infantry formation preparing period matchlock muskets with appropriate rests and deliberate loading; plain wool/linen clothing, leather equipment, restrained earth colors consistent with the unit miniature. No metallic cartridges, repeating actions or modern uniforms.

Shot 2: A measured single volley from the formation, smoke drifting across the line, then soldiers holding their ground while the camera moves to a steady full figure. Natural matchlock ignition and distant report, not rapid automatic fire. Convey formation discipline and ground holding; do not invent mechanical reload or morale rules.

After generation: retain exact prompts, model/account method and output attribution; verify immutable R2 objects and manifest entries; inspect desktop/phone playback and perform independent art plus listening review. No film quality is asserted by card-only tests.

## Drone-swarm audio provenance

The corrected soundtrack has cut-specific approval (user, 2026-11-29). Exact source/delivery hashes, rejected audio and reconstruction commands remain in the [prompt record](../../app/src/assets/cinematics/unit/drone-swarm.prompt.txt); whole-set listening and independent release review remain separate.
