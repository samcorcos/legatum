# 28 December 2026: bars that move only when a turn opens (#3653)

- A plain `transition: width` on a bar also runs when the player picks another city, because React keeps the element, and it
  ignores the Map animations switch. `ui/settle.css` allows the transition only while `data-settle="on"` is on the page.
- That mark is set from a store listener (`watchTurns`), not a React effect. The top bar measures itself in a layout effect,
  which fixes the new widths before a parent's effect runs, and then no transition starts.
- A rolling figure is drawn with `content: attr(data-roll) / ''` over the true text, so `textContent`, copy and the
  accessible name are right from the first moment. Never put the in-between number in the text.
