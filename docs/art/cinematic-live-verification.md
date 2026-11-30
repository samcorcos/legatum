# Cinematic in-game browser verification

Run the opt-in suite on the integrated #501 branch with its producer manifest and
WASM built from that branch's engine. The suite mounts the real app, injects
resolved-view/event fixtures through production moment builders, and renders the
production celebration lane. It tests event-to-film-to-card wiring; it does not
replay a full campaign or prove Rust acquisition/save-transaction parity.

## Run against real R2 media

From the repository root:

```sh
scripts/build-wasm.sh
cd app
npm ci
npx playwright install chromium
LEGATUM_LIVE_CINEMATICS=1 npx playwright test e2e/cinematics-live.spec.ts --workers=1
```

Run Playwright from `app/`. Select an installed compatible Chromium with
`LEGATUM_CHROMIUM=/absolute/path/to/chromium` when needed. Rebuild WASM when the
engine differs: an artifact from another rules version can invalidate save fixtures
even when the title screen renders. The verification environment has built and
smoke-tested matching rules-69 packages; the shipping package uses `wasm-release`
and the normal Binaryen `-O3` pass.

Do not substitute successful media responses, dispatch synthetic `playing` or
`ended` events, seek to the end, or disable CSP/network errors to obtain a pass.
Vite uses an ephemeral loopback port and stops after the suite. This development
suite does not establish hosted-CSP behavior: also build the shipping app and run
the hosted smoke test against the actual static-server headers.

## What the suite verifies

Real-media assertions require the expected immutable URL, decoded video frames,
nonzero dimensions and advancing playback time. Across 1440×900, 1000×600 and
390×844, the suite covers all 47 unit identities, eleven first contacts, eight era
transitions, opening/outcome films and the seven current world-wonder mappings.
Skip must reveal the right card and preserve keyboard focus and the queue. The
Drone Swarm film ends naturally before its card and the queued Archer event;
a wonder film also ends naturally before its readable history and later reopening.

Separate cases cover animations-off/reduced-motion no-fetch behavior, effects mute,
failed acquisition, repeat/load baselines, deliberate network-failure fallback,
and era reopening without replay. The load baseline case exercises the production
history model, not a disk save/reload transaction. Full acquisition resolution,
persistence/online transactions and independent visual/listening review are distinct
checks; the fixtures do not substitute for them.

The extra replacement-wonder case decodes the eight new #530 subjects directly.
This verifies their media URLs/codecs only. The current engine still exposes seven
legacy wonders; #499's approved nine-wonder roster must supply final identifiers,
card art and actual completion events before replacement gameplay integration can
be claimed. Alexandria's genuinely matching film is reused; Woolwich Royal Arsenal
must never substitute for Renaissance Venice.

Save `test-results` before another Playwright run replaces it. Network attachments,
failure traces and card screenshots identify the failed URL or transition. Watch
and listen to films normally for the art review; decoded frames and empty speech
screens do not establish visual or sound-design approval.

For a quick harness/fallback check without requiring successful remote media:

```sh
LEGATUM_LIVE_CINEMATICS=1 npx playwright test e2e/cinematics-live.spec.ts \
  --grep 'acquisition mappings|failed acquisition|disabled animations|network failure'
```

That subset cannot establish R2 playback success. Its deliberate network-failure
case aborts requests only to test graceful fallback; it never supplies fake video.
If remote access fails in a future environment, preserve the failure evidence and
repeat the same committed head in an authorized environment with actual access.

## Verification checkpoint (2026-11-29)

Current delivery verification passed all 84 producer-manifest objects' full GET
checksums, sizes, media types, cache/CORS headers and HTTP 206 range checks. The
same checks passed for all eleven original tracked cinematic files, including the
original Classical cut, which also reached a natural browser end. See `R2.md`
in the cinematic asset directory for the object inventory and migration boundary.

The initial 31-case run passed 28 cases; its three failures were the opening
lifecycle defect at each size. After fixing store-owned introduction cleanup,
all nine affected opening/outcome and wonder/history cases passed. The unchanged
unit, preference, error fallback and era cases retain their initial passing
evidence. This is coverage across the initial and targeted runs, not a claim
that the initial run was wholly green.

The shipping build passed and its dedicated hosted cinematic test started a real
new game, decoded the opening, let it end naturally, focused Begin and entered
turn one with no media CSP violations. Run that test with:

```sh
scripts/build-web.sh
cd app
LEGATUM_LIVE_CINEMATICS=1 npx playwright test --config e2e-hosted/playwright.config.ts cinematics.spec.ts
```

The unchanged source-binary guard verifies removal of the eleven legacy MP4s.
The PR records the published head and its exact-head CI; local runtime evidence
applies to the accompanying code. Whole-set independent art/listening approval
and the core replacement roster remain outstanding.

The original cloud run at `a1f163be` passed twelve nonremote cases but failed actual
Drone Swarm access with `ERR_TUNNEL_CONNECTION_FAILED`. That historical result is
not a playback pass and is not a current network blocker: public R2 access now
succeeds. Earlier local-worker playback reports remain attributed to their own
heads; they do not substitute for the current integrated-head verification.
