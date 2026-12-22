# An `:is()` list takes its strongest member's specificity (2026-12-22, issue 2417)

`touch.css` gives every control `min-width: 44px` through `:root :is(button, …, input:not([type='checkbox']):not([type='radio']), …)`.
An `:is()` takes the specificity of its strongest member, here two attributes, so for a plain button the rule counts as three
classes and an element. On touch it silently beats `.m-orb { min-width: … }` and even `:root:root .m-orb`. A phone rule for a
button's minimum size needs `:root:root:root`, and a test on a touch page: with a mouse the rule doesn't apply.
