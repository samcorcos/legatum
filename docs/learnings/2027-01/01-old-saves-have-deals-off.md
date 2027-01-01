## 2027-01-01: The older tour saves have deals and the goods industry off

- `p892-*` and `sidebar-mid-*` were made with both off, so a screen about trade looks finished in them and shows no price from any empire. Put `"deals":true` (and `"rule_experiments":{"industry":true}`) into the setup text before loading, as `advisor-treaties.spec.ts` does.
- Even then most empires there have no road to you. `trade-t120` is `src/test/marketState.ts` written out as a save: two empires met, both with a road, and one that beats the market (#4798).
- A Vite server left running from a stopped test serves edited modules with `?t=…`. A test that imports `/src/…` then gets a second copy of the module, with its own state, and nothing it sets shows on the page. Check that the port is free first.
- A save keeps the technologies of the day it was made, while `marketState.ts` takes today's. When #5000 moved Iron to Mining, `trade-t120` stopped knowing Iron and only the 3D tour noticed. After a change to the tree, give its players `treeTechs(true)` again. Edit a save in Python: JavaScript rounds the large numbers in `explored`.
