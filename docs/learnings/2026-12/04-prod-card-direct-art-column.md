# A build card with its miniature straight in the button lost 17 px to an empty column

The generic `.prod:has(> .item-art)` rule gives a build button four columns (art, name, cost, a 12 px arrow column). City-panel build cards
(`.production-choice`) put "Build ->" in column 3 and use three columns, but their override only matched art wrapped in `.prod-icons`.
An unavailable building (for example Walls of Constantinople outside Byzantium's first capital) renders its art directly in the button,
so it kept the empty fourth column plus its gap, and the name column lost 17 px: "Constantinople" spilled 1 to 2 px at 1000x600.

Fix: the `.production-choice` three-column override matches both shapes. When a card variant renders its art differently, check
`getComputedStyle(button).gridTemplateColumns` for a stray empty track before shrinking text.
