## 2026-12-31: All agents share one GitHub request limit

- **What happened:** a search through every CI run since 28 December for one failing test used up the hourly limit (5,000 requests). Every agent's `gh api` calls then failed with "API rate limit exceeded" for about 25 minutes, because all agents use the same GitHub account.
- **Why it cost so much:** one request per run to list its jobs, 24 at a time, and one per log. GitHub had several thousand runs in four days.
- **Do this instead:** take a sample and set a cap before you start, for example 300 requests in the hour. Begin with failed jobs. Reuse evidence already posted on an issue.
- **Check the limit on a real response.** `gh api rate_limit` showed 4,979 requests left while real calls were being refused. `gh api -i repos/samcorcos/legatum` prints the true `X-Ratelimit-Remaining` and `X-Ratelimit-Reset`.
