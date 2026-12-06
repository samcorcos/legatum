# Primary buttons clip outer glows

Date: 2026-12-06

`.btn.primary` draws its notched corners with `clip-path`, so any outer `box-shadow` (a halo or
pulse ring) on it is cut away and never shows. A call-to-action glow on a primary button has to
live inside it: animate the inset rule (`inset 0 0 0 Npx`) and an inset blur, as the online
room's Ready button does (`.lobby-go.needs-ready` in `app/src/lobby.css`). The advisor's ring
avoids this by being a separate fixed element outside the control.
