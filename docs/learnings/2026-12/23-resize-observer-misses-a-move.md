# A panel placed clear of the advisor must follow it, not only its size

**2026-12-23.** The nightly run failed `settle-lens.spec.ts` at 1440x900 with the advisor on: the Settle site card lay under the advisor card. It passed in every container run, so it looked like a flaky test. It was a real bug: on slower computers as soon as the card opened, and at full speed after panning the map.

The advisor card places itself again about 0.4 s after the map stops moving, by changing its `left` and `top`. The site card (`app/src/map/settleInspector.ts`) placed itself again only when the camera moved or when a `ResizeObserver` fired, and a `ResizeObserver` says nothing when an element only moves. If the map's last frame came before the advisor's move, the two stayed overlapped. The site card now checks the advisor's box each frame while it is open, which also covers an advisor card that appears later. The advisor ignores the site card, so the two can't chase each other.

- **To reproduce a failure that only CI sees:** slow the page with `Emulation.setCPUThrottlingRate` over a CDP session (4 was enough) and log both boxes each frame. At full speed the spec's own steps never overlapped; panning afterwards did.
- **In `happy-dom` tests with Testing Library, call `cleanup()`:** the suite runs without globals, so nothing unmounts by itself, and a `querySelector` in the second test finds the first test's element.
