## 2027-01-01: A new panel over the map must be known to the advisor

- Cause: the advisor finds what he points at by CSS selector (`Advisor.tsx::targetElement` and its neighbours), and finds free ground from a list of panels (`advisorStage.ts::readScreen`). The Empire view's side panel (#4798) was in neither, so he stood on it, and steps about the Victory race, Diplomacy and missions pointed at nothing.
- What changed: the panel counts as part of the turn dock in `readScreen`, which also keeps the conversation beside it. Adding it only to the list of things he must stay off leaves the conversation over its edge.
- A step also names its control, so a panel that shows the same thing under another control needs its own wording (`Advisor.tsx::stepInstruction`, kinds `panel-face` and `panel-ledger`).
- Check a new panel once with the tips on. Most states of the screen tour turn them off.
