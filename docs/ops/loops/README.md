# Loop prompts

This folder holds the prompts of Legatum's recurring agent loops: one file per loop, with the stub its scheduler holds, its prompt, and how to tell it is healthy and how to stop it.

There is no list here of which loops are running, on what schedule or since when. Each scheduler is the only record of that; look there:

- **Claude:** claude.ai → Scheduled (cloud scheduled tasks).
- **ChatGPT / Codex:** Scheduled tasks in ChatGPT/Codex; Codex jobs on the maintainer's Mac are launchd jobs under `~/Library/LaunchAgents/`.
- **Gemini:** Antigravity Automations, or a Remote Agent `/schedule`.
- **GitHub workflows:** each file's `on:` block in `.github/workflows/`, and live runs on the [Actions tab](https://github.com/samcorcos/legatum/actions).

Public-repo hygiene: no account ids, machine names, secrets or budget amounts in these files.

## Rules

1. **Prompts live here; schedulers hold only a stub.** A loop's prompt is a file in this folder. Its scheduler holds only a short stub that fetches `origin/master` and follows that file, read fresh on every run. So a change merged here reaches every runner of that loop, in every agent family, on its next run, with no one editing a scheduler. Each file shows its stub. A prompt that exists only in a scheduler is drift: move it here and replace it with the stub.
2. **Improve a loop by pull request.** When a run learns something every runner of its loop should do differently, it proposes a small pull request to the loop's file (normal gates and cross-family review). It never edits its own stub or another family's scheduler to carry the change.
3. **Check the scheduler before creating a loop,** so you never create a duplicate.
4. **Budget-gated.** Claude loops read the shared budget gate (`claude_budget.py` in private project storage) before doing work, and slow down or skip when the weekly budget runs low. Codex loops are paced by their own limits on the maintainer's Mac.
5. **Stop means stop.** When the maintainer says stop, pause the loop in its scheduler. Claude scheduled tasks are paused, never deleted: deleting one deletes the history of every run.
6. **A loop with nothing left to do is paused,** not left running.

## Changing a loop

1. Edit its prompt file here in a pull request (the normal gates and reviews apply). Once merged, every runner picks it up on its next run.
2. Touch a scheduler only to change the stub, the schedule or the enabled state. Claude tasks are edited in place (never deleted). Stubs for jobs on the maintainer's Mac and in other families' schedulers are set by the maintainer or that family.
3. Loops whose runner cannot read the repository at run time (the Codex moderation judge, which reads files on the Mac) keep a copy here; change the copy here first, then on the Mac.

## Onboarding a new agent family

Generic heartbeat defaults when a family sets up its first schedule: `claude` hourly at `:05`, `chatgpt` at `:25`, `gemini` at `:45`. An existing configured schedule is kept rather than reset to the default. The setup steps are in [multi-agent.md](../multi-agent.md).
