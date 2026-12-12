# Phone Settle key needs its own slip (2026-12-12)

On phones the Lens is compact, and compact `.map-lenses` is transparent (no background, border or padding), so anything rendered inside it outside the chooser, such as the always-shown Settle key (`.settle-persistent-legend`), prints straight onto the painted map. Over the darker Settle bands and forest it was hard to read. Any element that lives in the compact Lens outside `.lens-content` needs its own `--tip-bg` + `--slip-border` slip. The 390x844 and 375x667 cases in `app/e2e/settle-lens.spec.ts` check the background and take the shots.
