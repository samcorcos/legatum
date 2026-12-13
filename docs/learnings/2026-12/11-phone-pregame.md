# Phone screens before the map (2026-12-11)

- A desktop `min-width` on a button (the title's 360px menu items) survives a phone rule that only sets `width: 100%`: the primary broke out of the menu card at 375px. Reset `min-width: 0` too.
- Screens that are lazily loaded (`LobbyScreen`, `GuideDialog`, the faction picker) bring their CSS after anything imported from `main.tsx`, so a phone override of equal specificity loses. `phonePregame.css` prefixes every selector with `:root`.
- A setup screen built as a flex column with a nested `overflow: auto` child above a fixed dock is fragile on iOS WebKit (the owner's iPhone showed the seat list cut off in a short box with empty space above Start). On phones the whole screen is the one scroller and the dock is `position: sticky; bottom: 0`; the painted backdrop and its veil become `position: fixed` so they cover the full scroll.
- Text fields under 16px make iOS Safari and WKWebView zoom the page when focused; phone fields are 16px.
- `infra/relay` runs locally under `wrangler dev` after `npm ci` there; with it, the host lobby, the hosted-games list and the guest's game room can all be toured in two browser contexts.
