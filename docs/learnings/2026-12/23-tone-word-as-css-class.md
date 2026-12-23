# A tone word used as a bare class picks up another screen's rules (2026-12-23)

- The phone's Why? sheet gave each note its tone as a class. For a victory point line that was `vp`, which is also the
  desktop Victory race panel in `app/src/styles.css`, so the line was positioned over the text around it.
- Prefix a generated class with its component (`note-vp`). `phone-combat-leftovers.spec.ts` checks that no two lines of
  the sheet overlap (#2682).
- A city on 0 health is fought through its garrison: `defenderAt` returns the unit, so code that asks for "the city's
  column" with `!defUnit?.military` skips it. The column and the whole-fight block then showed two different totals.
