# Cinematic in-game browser verification

Run this opt-in suite on the integrated #501 branch with the current producer manifest.
It mounts the real app, injects resolved-view/event fixtures through production moment
builders, and renders the production celebration lane. It does not pretend to replay
a full campaign or prove Rust acquisition resolution. Existing engine tests cover that
boundary; these checks exercise acquisition-event-to-film-to-card wiring.

## Run locally against real R2 media

From the repository root:

```sh
scripts/build-wasm.sh
cd app
npm ci
npx playwright install chromium
LEGATUM_LIVE_CINEMATICS=1 npx playwright test e2e/cinematics-live.spec.ts --workers=1
```

An already installed compatible Chromium can be selected with
`LEGATUM_CHROMIUM=/absolute/path/to/chromium`. Do not substitute a stub media response,
fire synthetic `playing`/`ended` events, or disable CSP/network errors to obtain a pass.
Vite starts on an ephemeral loopback port and stops after the suite. The suite is not a
hosted-CSP test: also run the project's hosted smoke test against the shipping build.

All remote film assertions require the expected immutable URL, nonzero decoded video
frames/dimensions and advancing playback time. The full drone clip must end naturally,
hand off to its held card, then retain the queued Archer event. The other 47 identity,
11 first-contact, eight era and seven current-wonder mappings decode before Skip.
The current seven wonder identifiers are explicitly the current rules; this does not
claim films exist for the nine replacement wonders tracked in #530.

Three viewport suites cover 1440×900, 1000×600 and 390×844. Separate checks cover
animations-off/reduced-motion no-fetch behavior, effects mute, failed acquisitions,
repeat/load baselines, error fallback and focus. Save `test-results` before another
Playwright run replaces it. Network response/failure attachments, failure traces and
outcome-card screenshots identify exactly which URL and step failed. Audio quality
and visual polish still need human listening/viewing; decoded frames are not approval.

For a quick local harness/fallback check without successful remote media:

```sh
LEGATUM_LIVE_CINEMATICS=1 npx playwright test e2e/cinematics-live.spec.ts \
  --grep 'acquisition mappings|failed acquisition|disabled animations|network failure'
```

This subset cannot establish R2 playback success. The explicit network-failure case
aborts requests solely to test graceful fallback; it never supplies fake successful
video. If the full suite cannot reach R2, retain the failed network evidence and run
that same committed head in the maintainer's local environment with actual access.

## Initial cloud run (2026-11-29, integration base a1f163be)

Using `/usr/bin/chromium` and the existing rules-69 WASM artifact (no engine parity
claim), all 12 nonremote behavior cases passed across the three viewports, including
47 acquisition-to-card mappings per viewport. The strengthened error-fallback case
also passed at all three widths: after rejected Drone media, Continue reaches the
queued Archer card. TypeScript passed.

Actual corrected-drone remote playback failed: the trace reports
`net::ERR_TUNNEL_CONNECTION_FAILED` for its immutable R2 URL, no decoded frames and
no advancing playback. This is not a live-playback pass. Natural ending, all remote
mappings, opening/outcomes, and era/meeting/wonder live playback require the full
suite on the integrated head with network access. No visual/listening approval is
claimed by this test work. Save/online end-to-end serialization and hosted CSP remain
separate verification obligations; the load test here exercises the production
history-baseline model, not a disk save/reload transaction.
