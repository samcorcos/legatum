# Hourly check-in for long tasks

An agent acts only when something wakes it: a message, a finished subagent, or a change on a pull request it watches. On a long task those wakes thin out, and the work stops without anyone noticing. A timer in the same thread prevents that.

This is not a review sweep. Reviews are still dispatched directly, as soon as the work is reviewable ([multi-agent.md](../multi-agent.md)).

## When to set one

Set one at the start, without being asked, when the maintainer gives an open-ended task: "keep working on this until...", "handle all the tickets", "work on this overnight", or anything with many parts that will take more than about two hours. The lead of a running improvement loop sets one too, unless its own file sets a different interval.

- **One per task, in the lead's thread.** Subagents and reviewers don't set their own. Check the scheduler first, so there is never a second one.
- **Every 60 minutes.** In T3 Code use `schedule_task` bound to the current thread, with an interval of 3,600,000 ms. In a plain Claude Code session use `/loop 60m`. In other tools use their own scheduler, bound to the same session.
- **Not for short work,** such as one pull request, one review or a question.

Tell the maintainer the timer is on, and what will end it.

## Stub (the whole scheduled prompt)

Fill in the goal and the finish line in the maintainer's own words.

```text
Hourly check-in. Goal: <goal>. Finished when: <finish line>. Fetch origin, then read docs/ops/loops/check-in.md from origin/master with git show and follow its "Prompt" section. Read the file fresh on every run; never work from a remembered or pasted copy.
```

## Prompt

Keep this short. Look first, then act, then report.

1. **Goal.** Reread the goal and the finish line. Is the current work still the best way there, or has it drifted? If one approach has failed three times, change it.
2. **What changed.** List what merged, closed or opened since the last check. Look again at everything that was blocked, and at who or what blocked it:

   ```bash
   git fetch -q origin && git log --oneline --since='70 minutes ago' origin/master
   gh pr list --state open --limit 100 --json number,title,isDraft,mergeable,labels
   gh issue list --state open --limit 400 --json number,title,labels
   ```

3. **Agents.** Which of yours are working, finished, or stuck? Redirect or replace a stuck one. Leave healthy ones alone, and never stop work that belongs to another thread.
4. **Capacity.** Check processor load, build slots, disk and account limits (`legatum-run status`, `df -h` and the account limits, where the machine has them).
5. **Start more.** While there is room, start the next pieces now, before reporting. If builds are queueing, choose work that needs none: a design proposal, an audit, or sorting tickets. Follow the claim and [parallel work](README.md#intelligent-parallelization-across-and-within-loops) rules.
6. **Finished but not merged.** Send a reviewed pull request with green `ci-ok` and `peer-review` to its reviewer to merge, or to the maintainer if only they may merge it.
7. **Report in a few lines:** what changed, what you started, what blocks the rest, and what the maintainer must decide. If nothing changed, write one line. Don't repeat an unanswered question in full.

## Stopping

- **Finished, or the maintainer says stop:** delete the timer and say so.
- **Three checks in a row with nothing to start:** pause the timer, and say what the work is waiting for. Keep watching the pull requests that block it, and turn the timer on again when one of them clears.
- **Healthy:** each check starts work, clears a blocker, or gives a reason why neither was possible. A check that only repeats the last report is a sign to pause.
