# A panel squeezed between a banner and a story card hides, not shrinks (2026-12-25)

Issue: #2535.

From 700 to 960 px the open panel stands under a story card, and a connection banner pushes both down. At 700x600, disconnected with the longest reason, the panel was left an empty strip about 10 px tall. CSS can ask how much height is left: the left dock becomes a size container while the banner and a card are both up, and a container query hides its contents at 110 px or less (`online.css`). This works because the dock's height comes from its `top` and `bottom`, not from its contents.
