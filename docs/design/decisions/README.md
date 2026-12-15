# Design decisions log

Every design decision, with its date and the reason, in one place in the repository. The design itself is in `../design-doc.md`. Where a decision here is newer than a passage there, the decision wins.

## Where the decisions are

- `2026-09.md` to `2026-12.md`: the log as it stood in the former Claude Doc design doc, imported on 2026-12-15 (issue 1907). These files are closed: don't add rows to them.
- `<YYYY-MM>/<DD>-<slug>.md`: one file per decision from 2026-12-16 on, so that open pull requests never conflict on a shared table.

To find a decision, search the folder (`grep -ri "occupation" docs/design/decisions`). The skills (`legatum-design`, `legatum-factions`, `legatum-ui`, `legatum-art`, `legatum-rules`) hold the working detail and the reasoning style. This log is the dated record.

## Adding a decision

Add a new file `docs/design/decisions/<YYYY-MM>/<DD>-<slug>.md` in the same change that makes the decision:

```markdown
# <One-line decision> (<YYYY-MM-DD>)

**Decision:** what was decided, in the plain words a teammate would act on.

**Why:** the reason, the evidence, and the maintainer's words when they decided it.

**Supersedes:** the earlier decision it replaces, if any (its date and file).

Issue/PR: <numbers>.
```

Name people by role ("the maintainer", "the lead", "a playtester"). Leave out account and machine identifiers, local paths, and budget or spending numbers: the repository is public.
