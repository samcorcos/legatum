# The desktop layout starts at 700 px, not 701 (2026-12-25)

A window under 700 px wide is a phone (`PHONE_LAYOUT_QUERY`, `(max-width: 699px)` in `app/src/platform/phone.ts`), so
the desktop layout is drawn from exactly 700 px. Nine desktop rules were written `min-width: 701px`, among them every
step of the top bar's compaction (`styles.css`, `eraChip.css`, `ageCard.css`). In a window exactly 700 px wide the bar
measured itself and set `data-compact`, but no rule answered, so the date, the resources and the Age goal drew over
each other. A desktop rule's lower bound is `min-width: 700px`; `topbar.spec.ts` now has a 700x600 case.
