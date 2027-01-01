# Hiding part of the screen also means finding every lesson that points at it

2026-12-31. An open city now hides the minimap, the missions and This Turn. The advisor finds a control through
`targetElement`, which returns nothing for a hidden one, so a lesson keeps its words but loses its ring.

- Three lessons and tips had to wait for the city to close (`advisorModel.ts`, `advisorTips.ts`), and Map Yields, which
  was taught only with a city open, had to move to "nothing selected".
- Optional lessons are tried in order and the first match wins. Map Yields fits on almost every turn from 12, so with
  nothing selected it blocked the lessons on Diplomacy and deals until it was placed after them.

Before hiding a control, search `advisor*.ts` for its `data-advisor-target` name. When a lesson's condition gets wider,
move it below the lessons with narrower ones.
