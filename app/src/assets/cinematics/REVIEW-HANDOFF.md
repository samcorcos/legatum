# Cinematic asset handoff — November 28

The R2 manifest is the delivery contract. No new video binaries belong in git.
First-contact and wonder prompt files record selected takes, rejected attempts,
cut recipes and visual-review limits. The Classical prompt records the new
rower/workshop replacement; its old immutable R2 object remains available.

## Review and integration still required

- Independent Claude art review and actual listening review remain release
  gates. The production reviewer is same-family, and speech transcription is
  only a screen, not approval of ambience, sound quality or historical fit.
- Listen especially to the Mongols encounter around 5.49–6.49 seconds: the
  automated screen suggested a laugh, possibly horse breathing. Reject or
  revise if it contains an unintended human vocalization.
- Inspect the selected ITER cut, which ends at 10 seconds before a lettered
  crane plate appears. Its safety pictograms remain; it depicts a future
  completion, not today's operating status. Hagia Sophia is an artistic early
  Byzantine setting, not a precise reconstruction of its original decoration.
- Integrate the manifest URLs in the app, permit the host in CSP, and verify
  queue ordering, skip, mute/reduced-motion preferences, fallback on media
  errors, and transition to the faction/wonder cards. Asset upload does not
  establish those behaviors.
- Remove bundled videos from the app/build as part of the cloud integration;
  do not rewrite git history. Update the central PROVENANCE index and stale
  bundled-delivery instructions using these prompt records.

## Delivery evidence

All 28 manifest entries present before the final Eiffel selection passed full
HTTPS GET byte count/SHA-256, video/mp4, immutable caching, range 206 and public
CORS checks on November 28. Each later upload uses those same checks before
adding its manifest entry. R2.md also records a successful real Chrome playback
of Grand Bazaar through its end, with no media error. This is public-host
playback evidence, not in-app verification.

Cloud execution reported a CONNECT 403 from its network proxy before reaching
Cloudflare. Local download and Chrome playback succeeded. Do not weaken R2 or
zone security to compensate for the cloud proxy; resolve allowed network
access separately. Cloud can still implement and run checks against the
manifest while that environment restriction is addressed.

## Unit prototype addition (#500 / #501)

The initial unit prototype added `unit/keshig` (12.917s) and `unit/musketman` (12.032s),
bringing the set at that point to 31 films. Both new R2 objects passed full GET checksum/bytes,
video type and range/CORS checks; each played to completion in local Chrome,
1280x720, readyState 4, no media error. The selected Keshig edit and Musketman take
passed provisional visual review; automated speech screens were empty.
Independent art/listening and actual #501 film-to-card behavior remain pending.

The Musketman result depicts a generic seventeenth-century flintlock volley,
not the matchlock mechanism requested in the original prompt. Its selection
record preserves this distinction and museum evidence. The card's plug-bayonet
miniature depicts a different non-firing phase; the film's muzzles are bare.
The Keshig has separate formation and stationary archery scenes, not a combined
shoot/charge game action. Copy both manifest entries and adjacent `unit/` prompt
records to #501; no fabricated fallback URL is needed. Keep current stat/card
copy data-derived and leave the PR draft for Sam.

Three targeted manifest/lookup/CSP tests pass after these additions. The known
source-binary removal guard was excluded from that focused run; the inherited
11 tracked MP4s remain a separate #477 migration blocker. No new binary was added.

## Expanded unit production

Sam approved the remaining current unit art identities in #500. `unit/INVENTORY.md` is the delivery ledger; `byzantine-heir` is deferred while its retirement/reassignment is unsettled. The manifest is authoritative for uploaded immutable objects. Each adjacent prompt file records the exact generation prompt, source, selected duration, rejected candidates and known historical or motion limits. Read those limits before describing the film.

New batches receive full object checksum/bytes/type, Range206 and CORS checks, provisional frame review, and speech screening. Representative Archer public Chrome playback reached the end at 1280x720 without a media error. This does not substitute for independent Claude art review, full listening or the actual #501 acquisition-to-film-to-card checks. The cloud owner should take each complete asset batch from #492; canonical handoffs are posted on #501. The eligible production queue is complete: 47 unit films, 76 total manifest films, with only the Heir deferred. No paid generation remains running.

Final unit delivery: Peltast, War Elephant, Reislaufer and Panzer complete the roster. The Panzer is a stylized Panzer-family vehicle with six large visible road wheels and no skirts, not a mechanically verified Panzer IV; independent art review must assess that deviation. All selected unit films passed provisional frame review and empty automated speech screens. Full listening remains pending. The selected Tagmatic Soldier cut also played to completion in Chrome at 1280x720, duration 4.5s, readyState 4, no media error. The cloud owner should consume the final manifest and exact prompt/cut records, then complete independent review and acquisition/skip/error/preferences/repeat/load integration checks. No new MP4s were committed.


## Drone Swarm audio correction — November 29

Sam rejected selected v2's helicopter-like sound. The unit/drone-swarm entry now
points to a new immutable cut with original synthesized electric multirotor
audio; the picture stream is unchanged. Pick up the new entry and the updated
prompt/provenance record; do not restore the previous soundtrack. Technical
audio/delivery checks pass. Sam listened on November 29 and approved the correction: “sounds better.” Cloud imported it at a1f163be. This approval covers the corrected Drone Swarm sound; independent whole-set art and listening review remain pending.

## Approved replacement wonder roster — November 29

The old 76-film count covered the old seven wonders, not #530. The manifest now has 84 entries: eight new wonder objects while preserving every older entry, plus the existing Alexandria film reused for the ninth approved subject. `wonders/INVENTORY.md` is the exact roster ledger. New keys are MaribDam, GrandCanal, VenetianArsenal, SuezCanal, HighlandParkFordPlant, BletchleyPark, KennedySpaceCenter and Fab18; Library of Alexandria uses GreatLibrary. Cloud must explicitly map final engine IDs rather than substitute mismatched legacy subjects.

Every new object passed full GET SHA/bytes/type, Range206/CORS, provisional visual review and empty speech screening. Marib 10.026667s and selected GrandCanal 4s completed public Chrome playback at 1280x720, readyState 4, no errors. GrandCanal and VenetianArsenal use selected 0–4s human-work intervals, excluding later modern tire/aerial details. Kennedy v2 removes flags/lettering; Fab18 v2 shows one supported wafer throughout after rejecting a merging transfer. Suez's distant fenders/pennant and Bletchley's unreadable plate-like details remain explicit independent-review follow-ups. No generation remains running. Full listening, independent Claude review, final card art matching and real wonder-completion playback/skip/error/preferences still require completion by integration owners. No new MP4 was committed.

## Parent migration repair — November 30

Merged parent #477 at `fb11fa2632600212f4ab540cfd26eb4bc04f0eae` to carry its
verified R2 source cleanup and cinematic lifecycle fixes into this production
branch. The eleven legacy MP4s are now removed; the source-binary guard is
unchanged. All 84 manifest entries and their prompt records are preserved.
Earlier source-removal and cloud-access blockers above describe historical
checkpoints, not the current branch.

The four focused film-manifest/Cinematic/PeopleIntro/MomentLane suites pass
(48 tests), including the previously failing source-binary guard. TypeScript
and Vite packaging pass using the available rules-70 WASM artifact; this branch
is rules 69, so that packaging check is not matching-engine gameplay evidence
or a release build. Exact-head CI must rebuild the engine. Independent whole-set
art/listening and integration review remain pending; keep this PR Draft.
