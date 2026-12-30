# The constraint loop starts the next fix while the last one is being checked

**Date:** 2026-12-30

**Decision (maintainer):** the loop should remove constraints faster than one a day. Asked about specific rule changes, he left them to the agent's judgment, with the aim of shipping work in flight sooner.

**What changed:**
- Each fix is checked on its most direct effect after about 10 to 20 cases, usually within hours. The 24-hour totals only confirm it later.
- One fix is built at a time, but the next one starts as soon as the last is merged, if it should move a different number.
- The measurement also lists open pull requests that conflict or are approved, green and unmerged. Before, it saw only pull requests that had already merged.

**Why:** a 24-hour total takes a day to clear, which had become the loop's own speed limit.
