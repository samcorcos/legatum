# A tap area drawn with `::before` stays behind when its list scrolls

Date: 2026-12-22 (`app/src/mobile/trays/city.css`, `.m-qx`, issue 2417).

- `.m-x::before` is an absolutely placed 44 px square. If the button itself is not `position: relative`, the square belongs
  to an ancestor outside the scrolling list: the button scrolls, its tap area does not, and a tap on one row can remove
  the build of another.
- Narrowing a shared rule (`.m-qx` to `.m-now .m-qx`) took `position: relative` from the city page's buttons, which use
  the same class. Before narrowing a selector, list every place that uses the class and what else the rule gave it.
- A screenshot looks right. Scroll, then ask `elementFromPoint` who answers (`e2e/phone-city-tray.spec.ts`).
