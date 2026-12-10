## 2026-12-10: Ring the control the step asks for, not a bigger target with a different click

- Cause: the advisor's "queue research" step ringed the whole technology card on desktop and asked for Shift+click (or +, which only shows on hover). A plain click on the ringed card replaces the research path, so the queue was lost and the advisor asked again; a player clicking what glows looped between two technologies forever.
- Evidence: a scripted first game that clicked whatever the advisor ringed never left turn 1 (30 of 30 steps alternated Irrigation and Bronze Working).
- What changed: the step rings the card's + on every device and reads "Click + on <tech> to queue it next."; the ring marks its target with `data-advisor-target`, which keeps a hover-only + shown (`research.css`).
- Rule: when a step's ring covers a control whose plain click does something else, the step can loop. Ring the exact control, and test by clicking the ring's centre with no modifiers.
