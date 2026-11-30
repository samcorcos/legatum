# First-unit introductions (#500 / Draft #501)

Approved scope: every current player-acquirable unit identity, including faction replacements; Heir remains deferred. This implementation is stacked on Draft #477 for the shared cinematic lifecycle and immutable R2 manifest loader. No game rules or unit balance change.

## Delivery state

The fixed producer handoff `9165498e` supplies all 47 eligible unit film records. The original import contained only those unit entries. The combined integration now imports the complete 84-film producer delivery at d44c118d, retaining exact prompt/selection and provenance records. The registry covers 47 eligible identities using the existing art mapping. All eligible identities have producer-delivered films, the draft manifest again contains 47 unit films after importing the replacement drone-swarm audio from producer `b2e5fd60` (2026-11-29). Its rejected helicopter soundtrack is superseded; Sam approved the corrected soundtrack ("sounds better"); in-game verification and Draft-for-Sam gates remain. Missing manifest entries still reveal the full data-derived card immediately, without placeholder URLs or a base-unit film substituted for a faction replacement. Heir remains excluded.

Producer reports of delivery verification, provisional frame review and speech screening remain attributed evidence. Cloud playback is now reachable. Full-file delivery checks cover all 84 manifest films, and live browser checks exercise decoding, natural completion, queued films and card controls; see `cinematic-verification-2026-11-29.md` and `cinematic-live-verification.md` for exact evidence and limits. Independent art and listening reviews remain required. Exact prompt records preserve rejected sources, selected cuts and historical deviations (including the Musketman flintlock selection and Panzer’s stylized six-large-wheel/no-skirts vehicle, not a verified Panzer IV). The eleven legacy tracked MP4s were removed after their immutable R2 objects passed full-byte verification. Their Git history remains intact; the tracked-MP4 guard is unchanged.

## Behavior

The player's first successful built, bought, or upgraded matching unit after resolution produces a held introduction. A matching actual own unit must exist in the resulting view. A queued order, research unlock, enemy unit or failed acquisition does not trigger it. Keshig means the Mongols' Cataphract; another faction's Cataphract receives its own Cataphract introduction. Current capture events concern Settlers; there is no unit gift mechanic to synthesize. Introductions remain in the existing celebration queue even on a crowded turn.

Seen history travels in the optional UI-only `unitIntros` save envelope field, including autosaves and host exports. New campaigns reset it. Loading an old save baselines currently owned units without retrospective cards; old saves cannot recover a previously lost type's missing UI history. Same-game online rejoining uses the protocol game id and player, with bounded browser-local history. A host import carries its saved UI history; private guest histories are not exported by the host to another device. Blocked/cleared browser storage similarly cannot preserve a guest's lost-unit history across rejoining.

The card draws its name, role, abilities and numbers from existing unit/faction data. Keshig explicitly repeats the existing shoot-or-charge and shot/city limits. Select a unit for its orders and abilities; the card's How to Play button opens the existing How to Play section, also reachable from Menu after a unit is lost. Reduced motion and Map animations off suppress optional films. Skip/error proceeds to the card, with a short protected settling interval and Continue focus.

## Original prototype briefs (historical planning; selected outputs documented in unit prompt records)

Both films: two moving shots at most, roughly 8 seconds each; edit into a short introduction using the existing production pipeline. Match existing painted miniature costume/palette, historically grounded material and natural movement. No captions, logos, modern equipment, gore, or fake interface. Keep dialogue absent and sound restrained for the game's effects bus. These planning briefs are not claims about the selected outputs.

### Keshig — medieval Mongol guards, 13th-century steppe

Shot 1: Low travelling camera beside a small formation of Mongol guards riding across open steppe at dawn; practical layered felt, leather and lamellar equipment, composite bows and quivers, disciplined riding and warm dusty light. Film real moving riders and landscape, not a pan over a static painting. This is historically medieval despite its game's Classical research slot.

Shot 2: A closer moving view of a mounted guard drawing and releasing one composite-bow arrow toward a distant practice target while companions hold formation; resolve to a calm mounted portrait, with horse breathing, leather creak and wind. Do not depict a firing-and-charge combination as a single game action. The introduction card explains that each turn chooses a shot or a charge, never both, and a shot neither moves nor captures a city.

### Musketman — Renaissance early firearm formation

Shot 1: Slow lateral track along a small Renaissance infantry formation preparing period matchlock muskets with appropriate rests and deliberate loading; plain wool/linen clothing, leather equipment, restrained earth colors consistent with the unit miniature. No metallic cartridges, repeating actions or modern uniforms.

Shot 2: A measured single volley from the formation, smoke drifting across the line, then soldiers holding their ground while the camera moves to a steady full figure. Natural matchlock ignition and distant report, not rapid automatic fire. Convey formation discipline and ground holding; do not invent mechanical reload or morale rules.

After generation: retain exact prompts, model/account method and output attribution; verify immutable R2 objects and manifest entries; inspect desktop/phone playback and perform independent art plus listening review. No film quality is asserted by card-only tests.

## Drone-swarm audio release gate (2026-11-29)

Preserve the accepted v2 footage; replace only its soundtrack with a small electric multirotor buzz/whine. The rejected source and derived delivery hashes remain recorded in `drone-swarm.prompt.txt`. Replacement `c25f10376dadb77bca40d46f546a84996b90dcf2478597c27e3aca4382725d54` is imported for draft review (1,379,143 bytes, 8 seconds). The producer reports unchanged video stream, entirely replaced audio, and full GET/bytes/Range verification. Sam approved this replacement soundtrack on 2026-11-29; retain the in-game verification gate and keep this PR in draft. Speech screening alone does not approve sound design. Other films are unaffected; the maintainer's “other clip” is not identified.
