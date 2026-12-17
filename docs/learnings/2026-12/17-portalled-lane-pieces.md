# A portalled moment strip ended the whole lane on its own ×

2026-12-17, PR 2151 (issue 2139).

- The phone's timed moment strip moved into the shell's one notices column (`mobile/shell/Notices.tsx`) through a React portal. The moment lane (`celebrate/MomentLane.tsx`) watches every pointerdown and click on the window and ends the turn's story (`interrupt`) when the target is outside `.moment-lane`. A portal moves the DOM node out of the lane, so tapping the strip's × ended the whole story, not just that card, and the next card never showed. The e2e failed with "element not found" for the next card, not on the tap itself.
- Fix: the guard asks `closest('.moment-lane, [data-moment-lane]')`, and anything the lane portals elsewhere carries `data-moment-lane`. React events still bubble through the portal, but window-level DOM listeners only see where the node sits in the DOM.
