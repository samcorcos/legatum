# Native diplomacy: what the web's TypeScript knew that the core does not (2026-12-21)

Phase 2b, diplomacy and the victory race on the native screens (`crates/native/src/rivals.rs`,
`crates/client/src/diplomacy.rs`).

- **The core already lists every diplomatic action with its refusal** (`DiplomacyView::actions`: War plain and as a
  breach, leaving, each treaty offer, each answer, with `blocked_reason`, cost, betrayal and the wars it starts). The
  client logic is only the slots and the words: one ordinary diplomatic order per empire per turn (a new one replaces
  it, `queue_diplomacy`), one answer per call to arms, and a decline that never removes a War already queued on the
  sender (playtest 8.9.2). Porting those three rules is what kept the native page from repeating that bug; the
  headless test plays it on the 8.9.2 save.
- **`met` empty means nobody met, not "no record".** TS `unmetTeam` treats a missing `met` as every empire met (old
  saves); an empty list from a current core is a turn-1 game where nobody has met. The first Rust port tested
  `is_empty()` and showed Athens by name on turn 1.
- **An AI's price is a read of the game, so ask it once a turn.** `Game::suggest_deal_gold_json` runs the AI's deal
  valuation; the session caches it per (AI, treaty) until End turn, because every tap answers with a snapshot that
  redraws the open empire page.
- **No checked-in save has an AI that would agree to anything today** (every Alliance and Peace quote in the
  turn-20 and turn-117 fixtures is a refusal), so the willing path is tested with a quote passed to
  `rivals::offer_row` directly. An offer goes at the AI's price, or not at all: a refusal is said and never queued.
- **An open offer blocks both directions** (`You already have an open offer with them`): their offer to you blocks
  your offer to them. Where their offer is on the page, the blocked row is left out; answering it is the step.

## UI rules from the review of PR 2349 (to fold into `legatum-ui` once the "Native page kit" bullet is on master)

- Every page always has a dock, its filled button bottom right (the user: "the button in the bottom right, always
  there consistently"). When an answer waits it is "Answer Sparta" (or Decline plus a filled Accept); otherwise a
  filled "Back to the map". Never a quiet second button beside the filled one.
- Queued diplomatic orders read in the present tense until the turn ends: "Declaring War", "Offering Peace",
  "Accepting their offer", "Declining their offer", "Leaving the Alliance", "Closing borders". "War declared" is the
  resolved event, not the queued order.
- An action that would replace the order already queued toward an empire says so before the tap ("Replaces your
  Peace offer."), since one diplomatic order per empire per turn means the tap silently drops the other.
- A chip's accessibilityLabel carries its numbers ("Victory race: you 12 of 40 VP; Sparta leads with 14"), not
  just its name.
- The race chip lives on the top bar's research line, right-aligned: at 320 pt the turn, Gold and Science line has
  no room left for it. The research button keeps the layout priority, and the chip stays short ("12/40 VP ·
  Byzantium 14"); the full words are in its spoken label.
- A line does not repeat what the control below it says: the Peace line is just "No attacks." because the War row
  already says when war would start.
- "War declared" was not added to the copy lint: the web legitimately shows it for a War declared this turn
  (`AirWing.tsx`, `ForeignCityActions.tsx` badges).
