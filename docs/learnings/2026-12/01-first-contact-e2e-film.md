# First-contact test suppression must dismiss the film before the card

The cinematic integration's contrast smoke test waited for a research unlock while a first-contact film held the queue. The shared e2e helper only clicked the meeting card's Continue button, but that card does not mount until the film ends. The helper now skips only `moment-film` videos with a first-contact URL before dismissing the resulting plate. It leaves wonder, unit and era films to their own tests; `meetings: 'show'` still bypasses suppression.

The failing contrast case was reproduced against matching Rules82 WASM and passed after the helper change using system Chromium. This is test-harness queue handling, not a change to player-facing playback or an art/listening approval.
