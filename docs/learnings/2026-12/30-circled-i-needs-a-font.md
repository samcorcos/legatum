# The ⓘ character is an empty box without a font for it (2026-12-30)

- Our web fonts have no ⓘ (U+24D8). Browsers borrow it from an installed font, and a Linux machine without one draws an
  empty box. Screenshots from a machine that has the font look fine, so they do not show the problem.
- Use `InfoMark` (`app/src/ui/bits.tsx`): a plain "i" in a drawn circle. The same goes for any symbol outside the web
  fonts: use an icon or draw it.
- Found in the review of [#4360](https://github.com/samcorcos/legatum/pull/4360).
