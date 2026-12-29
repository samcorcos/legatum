## 2026-12-29 — Measure the connection indicator at its touch width

- Hiding the last resource name exposed a timing issue at 768 px. When the connection indicator first appeared, the top bar measured it at 16 px and kept the year. Then Tip added `data-tip-static`, widening the indicator to 44 px and clipping “Choose a technology”.
- Give the indicator its existing touch width on the first layout. The 768×1024 case in `app/e2e/topbar.spec.ts` covers the switch to online play with a treasury warning.
