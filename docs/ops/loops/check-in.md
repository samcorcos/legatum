# Hourly check-in for long tasks

An agent acts only when something wakes it: a message, a finished subagent, or a change on a pull request it watches. On a long task those wakes thin out, and the work stops without anyone noticing. A timer in the same thread prevents that.

This is not a review sweep. Reviews are still dispatched directly, as soon as the work is reviewable ([multi-agent.md](../multi-agent.md)).

## When to set one

Set one at the start, without being asked, when the maintainer gives a task with many parts that will take more than about two hours. It may be open-ended ("keep working on this until...", "work on this overnight") or have a clear end ("handle all the tickets").

- **Look for an existing one first.** Check the scheduler and the running lead thread. If the task already has a wake-up, reuse it and don't add another.
- **A loop's own file wins.** If it has its own stub, schedule, reporting limit or pause rule, follow that and not this file, even when the interval is the same. The [3D units](3d-units.md), [diplomacy](diplomacy.md) and [constraint](constraints.md) loops do. This file is for long tasks, and for a running loop whose file says nothing about how its lead wakes up.
- **One per task, in the lead's thread.** Subagents and reviewers don't set their own.
- **Every 60 minutes by default.** In T3 Code use `schedule_task` bound to the current thread, with an interval of 3,600,000 ms. In a plain Claude Code session use `/loop 60m`. In other tools use their own scheduler, bound to the same session.
- **Not for short work,** such as one pull request, one review or a question.

Tell the maintainer the timer is on, and what will end it.

## Stub (the whole scheduled prompt)

Fill in the goal and the finish line in the maintainer's own words. Include any deadline.

```text
Hourly check-in. Goal: <goal>. Finished when: <finish line or deadline>. Fetch origin, then read docs/ops/loops/check-in.md from origin/master with git show and follow its "Prompt" section exactly. Read the file fresh on every run; never work from a remembered or pasted copy.
```

## Prompt

Keep this short. Decide whether to go on, look, act, then report.

1. **Stop or pause first.** Start nothing new in these cases:
   - **The goal or deadline is reached, or the maintainer said stop:** pause the timer, let running work finish or hand it off, clean up, and report the result.
   - **This is the third check in a row with nothing to start:** pause the timer and say exactly what the work waits for. Turn it on again when that clears, whether it is a merge, an answer from the maintainer, a machine or a usage limit. Watch the pull requests that block it. For anything else, resume on the next message or wake that shows it has cleared.

   Pause timers and never delete them, so the history of runs is kept.
2. **Goal.** Is the current work still the best way to the goal, or has it drifted? If one approach has failed three times, change it.
3. **What changed since the last check.** Look up the issues and pull requests this task owns or waits for, by number, including closed ones. Then see what else merged since the time of the last check:

   ```bash
   gh pr view <number> --json number,state,isDraft,mergeable,labels
   gh issue view <number> --json number,state,labels
   git fetch -q origin && git log --oneline --since='<time of last check>' origin/master
   ```

   List the whole board (`gh issue list`, `gh pr list`) only when the task is the board itself, such as "handle all the tickets".
4. **Agents.** Which of yours are working, finished, or stuck? Redirect or replace a stuck one. Leave healthy ones alone, and never stop work that belongs to another thread.
5. **Start more, for this goal only.** Check processor load, build slots, disk and account limits (`legatum-run status` and `df -h`, where the machine has them). While there is room, start the next pieces now, before reporting. If builds are queueing, choose parts of this task that need none. Don't invent work to fill the time. Follow the claim and [parallel work](README.md#intelligent-parallelization-across-and-within-loops) rules.
6. **Finished but not merged.** Send a reviewed pull request with green `ci-ok` and `peer-review` to its reviewer to merge, or to the maintainer if only they may merge it.
7. **Report in a few lines:** what changed, what you started, what blocks the rest, and what the maintainer must decide. If nothing changed, write one line. Don't repeat an unanswered question in full.
