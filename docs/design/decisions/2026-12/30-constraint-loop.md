# 2026-12-30: An hourly loop finds and fixes what slows development down

- **Decision (user, 2026-12-30):** agents should find the constraints in the development process without him having to find them first, and fix them, "and only include me if it is necessary to do so. I would like you to be as autonomous as possible, as is aligned with the rest of our philosophy".
- **What it is:** [the constraint loop](../../../ops/loops/constraints.md). It runs hourly, separately from the machine health check. It fixes one constraint at a time, predicts the gain, checks it, and undoes fixes that did not work.
- **It replaces the ops supervisor** (`legatum-ops-supervisor`), so two agents do not share one job (user: "Yes"). The operations playbook, `legatum-ops`, stays.
- **It may change how agents work,** such as how often they push (user: "yes"). Running fewer agents or jobs in parallel still needs his approval, because that trades away output.
- **CI workflow changes:** he agreed that speed and scheduling changes may merge after independent review. Permissions, secrets, deploys and removing checks stay with him. The merge rules change in their own pull request.
- **Why:** he had been finding each constraint himself: full disks, a server drawing without its graphics chip, 40-minute CI runs, and pull requests that kept invalidating each other. CI was fixed, then slowed down again as load grew, and nothing was watching for that.
- **First measurement:** 137 pull requests merged in 24 hours. Of about 355 hours between opening and live, about 220 passed before the final commit was pushed, and 34 were spent approved and waiting only for CI.
