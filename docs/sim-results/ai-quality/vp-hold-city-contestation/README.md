# VP hold city contestation candidate (#448)

Status: **experimental candidate; not cleared for shipping**. This extends the existing
`contest_hold` pass to known at-war cities carrying enough public held points to break a
live rival-team hold. It does not introduce wars or change rules. City forces use the
existing siege forecast and coordinated assault execution rather than camp-guard combat.

Public score sources are matched to known city IDs: held captured capitals, completed
Great Works, Colonia Victrix, royal tombs, Yam Relay Stations and Imperial Diwans.
Age points, permanent Celtic sack points, a founder's own capital and unscored markers
are excluded. Unknown cities are not synthesized from public goal markers. A remembered
city can be nominated, with the existing siege forecast's unseen-garrison assumption.
A force needs a melee capturer, respects earlier orders and home-garrison checks, and is
rejected if its forecast misses the hold deadline. Only one positive-net source per team
is selected, priced against the recruited units' existing jobs.

## Evidence and limits

All 14 focused `contest::tests` passed; 56 tests matching `hold` also passed.
`cargo clippy -p legatum-ai --lib -- -D warnings`, `cargo fmt --all --check` and the
release example build passed. Focused cases cover the existing camps, modern city-force nomination, enough
removable VP versus the live hold margin, all four held goal-city kinds, Great Works,
permanent points, known versus unknown city data, Peace/Alliance/team/dead-owner exclusions,
missing capturers, late arrival, walls and garrison, earlier-order ownership and Normal AI.

The exploratory full-game screen uses the existing `contest_leader` example, 16 paired
seeds 4480001–4480016, eight shuffled Hard seats, 48×32 map, search off, cap 500.
The baseline executable was built from master `320eb4013449036d91f21d0871223370db1a493a`
(the draft's empty claim commit adds no code). Both arms use the same example and inputs.
Its “answered” metric means a campaign or nearby army appears within 15 turns of a leader
trigger; it does **not** prove that a city was captured or that a hold was reset. These
all-AI games cannot establish performance against a human or prove non-regression.

The 16-pair screen showed **no improvement in the pressure-response metric**: both
arms answered 14 of 17 triggers and had no capped games. Winners were unchanged in all
16 pairs. Four raw rows differed; mean end turn rose from 238.375 to 241.5625, campaign
starts from 864 to 879 and insufficient-army aborts from 239 to 249. These counts do not
establish stronger hold contestation, and longer games alone are not an AI-quality gain.
The candidate remains unvalidated; do not infer non-regression from unchanged winners
in this small sample.

Results are in `paired-screen.json`; each row preserves the seed, winner, end turn,
leader-trigger/pressure counts and campaign counts from both arms. Full local raw output
was retained separately. No private recorded gameplay is included.

## Required next step

Run the recorded designer-seat gate from `tools/hill-climb/README.md`: 96 paired hybrid
salts per cell with no late-cell regression, plus the quiet T60 guardrail (no more than
0.3 fewer founded AI cities per seat or 10% less AI Science). Inspect actual city strikes
and hold resets in at least two non-held-out positions before claiming the intended
mechanism works in human games. The needed private tapes, state streams and cell list
are not present in this workspace; only `cells.example.json` was found. This is the
existing evidence blocker tracked by #386/#370, not a new human decision.

The matching `ai-architecture.md` rules reference and shared AI progress log also need
the isolated learning folded in after the overlapping #426/#438 work clears.

Keep the PR Draft until that evidence is available. A green CI result or a small
all-Hard screen is not a substitute for this gate.
