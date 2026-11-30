# Daily workflow efficiency log

Use this small log to compare multi-agent workflow outcomes over time. It records evidence visible in GitHub and the cadence explicitly configured for a heartbeat. It is not usage telemetry, and it does not estimate provider allowance, quota, token volume, or spending. Keep provider account and usage information in private records.

The template is [`workflow-efficiency.csv`](workflow-efficiency.csv). It is header-only until someone records an observation; no baseline or sample measurements are claimed here. There is no recurring job or new automation: update it manually when a daily check is useful.

## One daily observation

Add at most one row per UTC date and agent family. Include source links to the issues and PRs behind the counts. Use the family shown by the repository's `author:<family>` labels or an explicitly attributed review. Record a model only when the runtime or provider identifies it; otherwise leave `observed_model` blank. Leave a value blank when it was not checked; enter `0` only when the source was checked and showed none.

- **Issues completed:** count each claimed issue once, on the date it is closed as done. Do not count duplicate, declined, or superseded issues as completed work. If an issue led to multiple PRs, count one issue.
- **Task size:** assign each completed issue one approximate size using the same rubric each day: small = one bounded change with local validation; medium = related changes across files or a focused review/validation step; large = multiple subsystems or substantial investigation and validation. These are judgment calls, not measured effort. Compare counts within size buckets; do not combine them into an unweighted productivity score.
- **PRs merged:** count distinct PRs merged that day. A PR with contributors from multiple agent families may appear in each contributing family’s row; deduplicate by PR number when calculating repository-wide totals. This is a delivery outcome, not another completed task.
- **Review verdicts:** count one final, explicitly attributed canonical verdict per reviewer and PR for the day. Do not count discussion comments or pending reviews as verdicts.
- **Changes-requested rounds:** count one round for each distinct review cycle in which a reviewer requests changes on a PR; several comments in the same cycle are one round.
- **Idle heartbeats reported:** count only runs explicitly reported as having no useful work to do. Missing GitHub activity is not evidence of an idle run.
- **Configured cadence:** record the heartbeat interval in minutes from the scheduler setting that was checked that day. It describes the configured interval, not actual run count or productive time. The ChatGPT heartbeat cadence has changed to hourly; confirm the scheduler before recording a value. A longer interval alone does not imply proportional savings because a run can continue productive work between wake-ups.

## Private allowance note

If a weekly allowance check is useful, keep a separate companion record in a private location outside this repository and all tracked paths. One row per observation can contain the observation date, remaining allowance and unit or percentage exactly as the provider reports it, the reported reset time, and a brief note about other account use. Record no account values here. A provider-reported allowance is not a raw token count; do not convert it to tokens or infer an account baseline when none is known.

Use the linked GitHub records as evidence and keep the definitions stable between observations. Treat the size buckets and any conclusions drawn from them as estimates. Do not infer model identity, time worked, tokens, or savings from issue or PR counts.
