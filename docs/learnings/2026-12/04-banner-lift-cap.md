# A token behind a city banner needs more than half a hex of lift

`render.ts::bannerLift` raises a token on the hex above a city so its head and owner disc show above the zoomed-in
banner. It was capped at half a hex. At zoom 0.62 the banner's top sits about 1.1 hex above that token's centre
(25 px at a 22 px hex), so the capped lift left the token's top below the banner's top: the whole figure hid and only
an edge of the owner disc showed. The nightly `tour/unit-north` check (share of changed pixels in a strip above the
banner) had passed narrowly and fell to 0.24 against its 0.25 floor on 2026-12-04, after a day of map-art changes
around the token. The cap is now 0.8 of a hex, so the token's centre stays on its own hex and its disc and head clear
the banner at every near zoom. When the banner's height or rise changes, check the hex-above case at the lowest
near zoom, where the banner is tallest relative to a hex.
