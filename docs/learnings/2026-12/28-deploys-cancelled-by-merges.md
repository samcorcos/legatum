## 2026-12-28: merges came faster than a deploy, so the site stopped updating

- Cause: `deploy-web.yml` had `cancel-in-progress: true`. A deploy job typically takes 14 to 18 minutes, plus queue time. On the evening of 2026-12-27, pushes that needed a deploy came about every 7 minutes on average, and repeatedly cancelled in-flight deploys.
- No deploy succeeded between 20:47 UTC and 01:42 UTC, almost five hours. After a build failure at 21:52 UTC (#3578 fixed it), 26 deploy runs in a row were cancelled.
- Those cancellations did not show as failures. To check deploy health, look at the age of the last success (`gh run list --workflow deploy-web.yml --status success --limit 1`), not only at whether the latest run failed.
- Fix: `cancel-in-progress: false`. The running deploy continues and GitHub keeps only the last run to enter the pending slot, so a burst of merges costs one more deploy, not one each.
- Rule: a job that must finish to be useful, and takes longer than the gap between its triggers, must not cancel itself.
