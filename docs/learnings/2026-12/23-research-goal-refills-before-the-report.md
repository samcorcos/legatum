# A research goal refills the queue before the report

Date: 2026-12-23
Issue: #2807.

- **Fault:** with a research goal set, finishing the last queued technology made the turn report say "Research queue finished: choose next", though the goal had already chosen. `process_research` sent `ResearchQueueAdvanced` with nothing next, and only refilled the queue afterwards in `normalize_research`.
- **Fix:** the goal refills the queue first, so the event names the next technology. Only the event changes. The state after the turn is the same, so saves and tapes keep working and `RULES_VERSION` stays.
