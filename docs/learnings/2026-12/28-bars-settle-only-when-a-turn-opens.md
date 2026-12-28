# 28 December 2026: bars that move only when a turn opens (#3653)

- A plain `transition: width` on a bar also runs when the player picks another city, because React keeps the element, and it
  ignores the Map animations switch. `ui/settle.css` allows the transition only while `data-settle="on"` is on the page.
- That window lasts about 0.6 s, so it is not enough alone: a player can pick another city inside it. A bar that shows several
  things in turn gives `Fill` a `subject` (city and item, technology), and another subject gets a new element, which cannot
  slide. Hiding the page or turning motion off closes the window at once.
- That mark is set from a store listener (`watchTurns`), not a React effect. The top bar measures itself in a layout effect,
  which fixes the new widths before a parent's effect runs, and then no transition starts.
- A rolling figure is drawn with `content: attr(data-roll) / ''` over the true text, so `textContent`, copy and the
  accessible name are right from the first moment. Never put the in-between number in the text.
- The Latin subset of Libre Franklin has no fixed-width digits, so the drawn figure is narrowed to the true figure's box, and
  a figure that gets shorter (1,000 to 915) does not roll: it would cover the icon beside it.
