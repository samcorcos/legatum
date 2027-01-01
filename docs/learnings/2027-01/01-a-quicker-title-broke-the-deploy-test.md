## 2027-01-01: A quicker title screen broke the deploy's browser test

[#4894](https://github.com/samcorcos/legatum/issues/4894). Six site deploys in a row failed on `a kept build plays from its own address` in `app/e2e-hosted/hosted.spec.ts`: the request for the Athens portrait was cancelled.

**Cause.** Since #4874 the flat map does not wait for terrain art, so the title screen's picture preload starts earlier. The setup screen then redraws while the portrait loads, Chromium cancels that request and fetches the picture again. This happens while a test intercepts requests, as in [#3632](https://github.com/samcorcos/legatum/issues/3632). In a log of the requests the picture had loaded about 80 ms after the cancelled one.

**What to do.** A hosted test that intercepts requests passes a `dropped` set to `watch()` and then checks with `droppedThatDoNotLoad()` that each cancelled picture loads. A missing picture still fails.

**These tests run only after merge**, in `deploy-web.yml`, so a pull request that breaks one passes CI ([#4895](https://github.com/samcorcos/legatum/issues/4895)).
