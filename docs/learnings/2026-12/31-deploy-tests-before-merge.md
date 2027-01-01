## 2026-12-31: run the deploy's tests before merge, on a site built the way the deploy builds it (#4895)

The tests in `app/e2e-hosted/hosted.spec.ts` ran only in `deploy-web.yml`, after merge. Two changes passed CI, merged and then stopped every deploy (#3632 and #4894). They now run on pull requests too, as `e2e-smoke (3 of 3)`.

Running them on the site CI already had would have missed one of the two. On GitHub's Linux runners, using each commit's own hosted tests:

| Commit | CI's ordinary site | Site with stand-ins for the live site's addresses |
| --- | --- | --- |
| `f2562ab52`, last good deploy before #3632 | passed 3 of 3 | passed 2 of 2 |
| `110831fa2`, failed deploy (#3632) | **passed 3 of 3** | failed 2 of 2 |
| `46499caf7`, last good deploy before #4894 | passed 3 of 3 | passed 2 of 2 |
| `e89c46532`, failed deploy (#4894) | failed 3 of 3 | failed 2 of 2 |

One of the three runs on the ordinary site also included the `mapSurface` tests.

The live site is built with addresses for game uploads, accounts, questions and feedback. The likely reason it matters is the upload address: with it set, the test intercepts requests, and a comment in the test says Chromium then fetches some pictures again and cancels the first request. The four addresses were not tried one by one. The older smoke tests cannot share that build: 11 of the 12 in `contrast` and `turn-flow` fail on it. So these tests have their own leg and build.

When a check moves earlier, prove it on the commits whose deploys really failed, not only on a healthy one.

Still found only by the deploy: a fault that needs the older builds' files copied from the live site (#3104), and a fault only in the optimized engine.
