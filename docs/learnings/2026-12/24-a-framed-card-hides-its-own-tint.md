# 2026-12-24: a framed card hides its own background and inset shadow

`--frame-image` is a `border-image` with `fill`, so the browser paints its opaque paper over the element's background
and over any inset `box-shadow`. On Choose your seat both the hover tint and the empire-coloured top edge of an open
seat's card were in the stylesheet and never showed.

To tint a framed card, draw only the frame's edges and give the card its own opaque background:
`border-image-slice: 5; background: color-mix(in srgb, var(--pc) 14%, var(--panel)) padding-box;`.
