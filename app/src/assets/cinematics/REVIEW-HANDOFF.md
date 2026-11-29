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
