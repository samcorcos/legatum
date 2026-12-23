## 2026-12-22: A breakdown tooltip without a `summary` opens an empty bubble on hover

- `Tip` treats content with a `bd` class as a breakdown: a click opens it, and a hover shows only `summary`. It can write that line itself for a `BreakdownTable` or `YieldSourceTable`, not for a hand-built `<div className="bd">`.
- The city panel's growth bar had such a `div` and no `summary`, so hovering it opened a blank bubble. Give every hand-built breakdown a `summary`.
