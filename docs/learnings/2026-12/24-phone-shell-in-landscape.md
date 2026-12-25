# 2026-12-24: the phone layout also runs on a small phone on its side

The phone shell goes by width (under 700 px), and the iPhone app allows landscape, so a 667x375 screen gets it too. A
sheet height that subtracts a fixed number of pixels can look right at 320x568 and still leave no room there: capping
sheets 168 px below the top left the turn report 29 px at 667x375, and none at 568x320. Check any such cap at 667x375.
`e2e/tour/closed-connection.spec.ts` does.
