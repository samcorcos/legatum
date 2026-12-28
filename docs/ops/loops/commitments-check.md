# Daily commitments check

The scheduled task holds only the stub below, so it reads this file from `origin/master` on every run: a merged change here is live from the next run. The ledger it reads is private project storage, not part of this repository. **Healthy:** a run in the last 26 hours. **Stop:** pause it in Scheduled.

## Stub (the whole scheduled prompt)

```text
Run the Legatum loop "Daily commitments check" for samcorcos/legatum. Fetch origin, then read docs/ops/loops/commitments-check.md from origin/master and follow its "Prompt" section exactly. Read the file fresh on every run; never work from a remembered or pasted copy.
```

## Prompt

```text
Daily commitments check (8:41 AM ET). Read /mnt/project-files/commitments/ledger.md. For every row not `live`: check origin/master of samcorcos/legatum (git log, grep the code), open PRs, and the owner thread's state (list_threads: offline, blocked, idle >24h, resolved without the PR landing). Update each row's State and Evidence; set `live` with the PR when it has landed on master. Also scan the last 24h of project chat (read_project_chat) for new decisions or approvals from the maintainer and add rows for them.

7-day rule: any row whose State is `waiting on <maintainer>` (or otherwise waits on a reply from the maintainer or anyone else) where 7 full days have passed since the ask was last put to them with no reply, set State to `closed: unresponsive (<date>)` and keep the original ask in the row. A reminder or re-posted ask from an agent does not restart the clock; only a reply from the person asked does. Rows explicitly parked (`parked`) are exempt. If the maintainer later answers a closed row, reopen it with the right state. On GitHub the same rule is in docs/ops/multi-agent.md "Unanswered asks close after 7 days" and is applied during on-demand board sweeps, not by this check.

Then message the coordinator (message_coordinator) with only the slipping rows: no owner, owner thread offline/idle >24h, waiting on the maintainer for >24h (with the date it will auto-close), rows closed as unresponsive today, or an in-progress row with no commit or PR in 48h. One line each, with a recommended next step. If nothing slipped, say so in one line. Do not start fixes.
```
