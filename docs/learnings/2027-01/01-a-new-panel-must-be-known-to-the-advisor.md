## 2027-01-01: A new panel over the map must be known to the advisor

- Cause: the advisor finds what he points at by CSS selector (`Advisor.tsx::targetElement` and its neighbours), and finds free ground from a list of panels (`advisorStage.ts::readScreen`). The Empire view's side panel (#4798) was in neither, so he stood on it, and steps about the Victory race, Diplomacy and missions pointed at nothing.
- What changed: while the panel is open, `readScreen` ends the map where the panel starts and uses the two map buttons as his dock, so he stands on them. Counting the panel itself as his dock looked right in a unit test and made him vanish: it reaches the top of the screen, so nothing was left to stand on.
- A hidden panel keeps its box. The small map is hidden there, and his card was still cut short to leave room for it (`lenses.css`, `Advisor.css`).
- A step also names its control, so a panel that shows the same thing under another control needs its own wording (`Advisor.tsx::stepInstruction`, kinds `panel-face` and `panel-ledger`).
- Check a new panel once with the tips on. Most states of the screen tour turn them off.
- A panel that scrolls by itself also belongs in the list in `Advisor.tsx::bringIntoView`. At 1000x600 the step “Click Make a deal” ringed a button whose lower edge was cut off.
