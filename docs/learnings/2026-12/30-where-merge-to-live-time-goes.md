# Where the time from merge to live site goes

Measured over the 101 merges that needed a deploy in the 24 hours to 20:23 UTC on 2026-12-30 (29.5 hours in total, #4399).

- **No deploy is cancelled while it runs.** The `cancelled` runs in `deploy-web.yml` are waiting ones that a newer merge replaced. That cost 1.9 hours in total. Cancelled CI runs on `master` do not delay a deploy, which does not wait for them.
- **The deploy job is two thirds of the wait** (18.9 hours, typically 10.9 minutes a run). Waiting behind the previous deploy cost 5.5 hours, and waiting for a runner 3.0 hours. A shorter job shortens the queue behind it too.
- **Building the engine is about half of the job:** 3 min 46 s to compile and about 85 s in `wasm-opt`.
- **Reuse has to be counted per deploy, not per merge,** because one deploy can carry several merges. On 2026-12-28, 25% of deploys had the same engine inputs as the one before. On 2026-12-30 it was 41 of 82, because deploys had become faster and carried fewer merges each.
- **Every deploy adds about 34 files to the site for three days.** `carry-assets.mjs` then stopped the deploy above 18,000 files in `assets/`, and it held 17,019 at 20:53 UTC on 2026-12-30. More frequent deploys bring that limit closer.
