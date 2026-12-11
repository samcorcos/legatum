## 2026-12-11: World wonder VP text drifted from the rule in five places

- Cause: rules 108 cut a world wonder to 1 VP for its builder only while held (`scoring::GREAT_WORK_VP`; a captor scores 0). `data.ts` summaries, `greatWorkRules`, the Guide and the ledger's held header were updated, but the Masonry-era unlock card, the score ledger's wonder row, the city panel's wonder heading and empty-state hints, and the near-victory alarm (`NEAR_RULE`) kept the older "holder scores 2 VP, capture takes it" wording. A live game showed +2 on the unlock card and +1 on the production row for the same wonder (#1515).
- Fix: every surface now says +1 VP, builder only, while held; the numbers come from `GREAT_WORK_VP` instead of literals.
- Rule: when a VP value or ownership rule changes, grep player text for the old number and for "holder"/"capture" wording, not only the data table. Hard-coded VP literals in JSX (`n={2}`) are invisible to data-driven checks.
