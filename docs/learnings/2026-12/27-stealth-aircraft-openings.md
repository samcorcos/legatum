## 2026-12-27: Openings on a closed 3D hull

- The aircraft hulls are closed, so a dark inlet or nozzle can't be cut into them. Put a raised lip round it and a dark floor just behind the lip. A deeper floor lets the wing root or tailplane inside the hull show through the hole. `hollow()` in `tools/art/tabletop/units/jets.py` draws the dark inside. Check each opening from its own mouth at both levels, because views from overhead hide the fault.
- Two sheets that share a layout may still hold different paint. Row 1, column 2 is grey on the Stealth Fighter and teal on the Stealth Bomber. Read the colours before sharing a swatch.
- The local dev server shows the 3D map only with `VITE_LEGATUM_MAP_PREVIEW=1`. Without it `?map3d=1` stays on the painted map and `data-map-status` reads `off`, with no error.
