**AlphaZero settlement choice (Refs #4320, 2026-12-30): stopped, nothing shipped.**

- **Goal:** an AlphaZero-type player at least as strong as Live Hard. This Fast Hard test asked whether a Settler should found now or keep walking to Hard's chosen site.
- **Setup:** engine `4919c2af`, 122 six-player maps, 48 eligible positions, 768 matched pairs. The diagnostic chose a branch from eight continuations and scored it on the other eight.
- **Result:** Fast Hard won 146 of 768, always founding 118, and the diagnostic 150. Across all maps the diagnostic gained 0.20 points over Hard (95% interval −1.02 to +1.74).
- **Why stopped:** the [plan](https://github.com/samcorcos/legatum/issues/4320#issuecomment-8229167436) required at least 2 points and a lower bound above zero. The diagnostic also used finished outcomes that a real player cannot see.
- **Limits:** it says little about choosing among several sites, repeated tactical decisions or Live Hard's strength.

[Full result](https://github.com/samcorcos/legatum/issues/4320#issuecomment-8230165975).
