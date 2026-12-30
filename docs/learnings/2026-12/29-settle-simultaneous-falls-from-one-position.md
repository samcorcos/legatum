## 2026-12-29: Settle simultaneous events from one position, and count only what the viewer can see

From the review of #4129 (the fall of Constantinople, #4123).

- **Order dependence hides behind "after all movement".** The fall ran once, after every army had moved, and still depended on unit ids: it walked the capture events in order and changed the game between two falls. Two Byzantiums that took each other's capital had one survivor, picked by whose unit was made first. Work out every outcome from the same position first, then change anything. Test it by making the same units in both orders.
- **A public number built from the full state leaks.** `CapitalFallView::towns` left out cities Byzantium only occupied, so the count told a rival what an unseen city was. Build such a number from the viewer's own city list, and give the rest as "you have not seen N more", taken from a figure that is already public.
- **A new outcome that skips a state needs every warning about that state checked.** The fall settles occupied cities the same turn, but the forecast, the garrison warning and the advisor still said "until Peace". The fix with the least code was one core helper (`occupation::entering_lock`) that all of them read.
