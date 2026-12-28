# Measure the full advisor card before reserving space for a step

On turn 117 at 720×600, the centred 280 px card reached 116 px into the selection panel. Shortening the floating card would still hide the heading. With a unit or city selected, the report instruction and its controls fit in 47 px below the panel (#3852).

- Choose from the final full-card position, after trying the free edges. Measuring the strip as the next full card would undo the very change that cleared the overlap.
- Compare the original dock bounds across frames. The strip takes up to 64 px and leaves an 8 px gap. Adding that reservation back when checking the dock keeps the choice stable.
- Keep the same button mounted when Why? changes the layout. Check keyboard focus, the ring and an actual click in the shortened list. Repeating scrollIntoView after the player scrolls would bring back the [earlier scroll bug](26-advisor-ring-pulled-the-scroll-back.md).
