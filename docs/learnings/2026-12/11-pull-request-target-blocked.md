# GitHub blocks `pull_request_target` on public repositories by default (2026-12-11)

From 2026-12-04 ~21:00 UTC every `pull_request_target` run in this repository (peer review, Kanban sync, needs-human hygiene, moderation) ended in `startup_failure`: zero jobs, no logs, and nothing in the REST API says why. Runs of the same workflows on `issue_comment`, `issues` and `push` kept working, so peer review only updated when someone commented.

The reason shows only on the run page in the web UI: "GitHub restricts `pull_request_target` on public repositories by default. To allow the event trigger, configure an Actions policy." GitHub added a default Actions event policy that blocks the event on public repositories; repositories that had not configured their own policy were switched to enforce mode.

- To keep a `pull_request_target` workflow, add an Actions policy (Settings → Actions → Policies) that targets that workflow file and allows the event. A policy that targets one workflow leaves the default block on every other workflow.
- Prefer `pull_request` when the job needs no write token or secrets. Peer review cannot: a `pull_request` run uses the PR's own copy of the workflow, so a PR could edit the gate that judges it.
- A `startup_failure` with no jobs is silent. Nothing alerted for a week; the loop registry health check found it.
