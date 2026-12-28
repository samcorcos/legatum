# "Beside a panel" can be the middle of the map (2026-12-25)

`cardEdgePosition` tries the window's two edges, then a place beside each open panel, and does all of that for one
height before the next. The connection banner and the minimap count as panels. So once the banner pushed the advisor's
card off its usual place, "beside the minimap" at one height won over a free window edge a little lower, and the card
stood mid-map. When the banner is the cause, `Advisor.tsx` now tries the bare edges at every height first.
