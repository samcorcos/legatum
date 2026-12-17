# An ellipsis can show while scrollWidth says the text fits (2026-12-17, #2152)

- `el.scrollWidth <= el.clientWidth` misses a text overflow of under a pixel: both are rounded integers, so a 164.3 px name in a 164.05 px box reads 164 against 164 while the browser still draws "Upgrade Alpine Redou…". To test that a one-line label with `text-overflow: ellipsis` is whole, compare unrounded widths: a `Range` over the element's contents (`range.getBoundingClientRect().width`) against `el.getBoundingClientRect().width` (`app/e2e/walls-one-name.spec.ts`).
- Measure after `document.fonts.ready`: the fallback font is narrower, so a check that runs before Libre Franklin loads can pass and the screenshot taken after it still shows the ellipsis.
