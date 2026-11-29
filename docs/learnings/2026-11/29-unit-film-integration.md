# 2026-11-29: Unit introduction films need separate transport and transition checks

Refs #500 and #501. Written by ChatGPT (OpenAI; agent: chatgpt).

Integrated only the two unit-film manifest entries, exact prompt records and
provenance rows from asset commit 060ecc10. Existing manifest entries were
preserved. No cinematic binaries were added. The Musketman record preserves the
producer's disclosed flintlock result despite the matchlock prompt; independent
art and listening review remain outstanding.

UnitIntro already selects `unit/<id>` through the manifest. Tests now use both
actual manifest URLs and dispatch the media ended event to verify the held card,
Continue focus and immediate Escape guard. These are transition tests, not media
decoding or network-delivery evidence. The card layout tour explicitly requests
reduced motion so adding a film cannot invalidate its card-only assumptions.

Cloud Chromium's actual remote request failed with ERR_TUNNEL_CONNECTION_FAILED;
direct downloads also failed. The producer's independent local transport checks
are recorded in the asset branch, but this session could not repeat actual remote
playback through to the card. That check belongs in the capable local session.
Do not report mocked ended events as a successfully watched film.

The existing eleven retained MP4 files still fail the source-tree migration guard.
This integration does not remove them or weaken the guard. Keep the stack in Draft.
