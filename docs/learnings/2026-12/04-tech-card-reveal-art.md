# Tech card art comes from one lookup; special cases belong there

2026-12-04. The tech tree's card rows showed "Reveals Niter" with no picture while the side panel's
ledger showed the Niter medallion. The ledger (`BenefitLedger.tsx`) special-cased resource rows, but the
tree card (`TechTree.tsx` `CardBenefit`), its art prefetch (`techTreeArt.ts`) and the hovercard all ask
`unlockEntryArt` in `unlockArt.ts`, which looked for an `effect-<tech>` painting that does not exist for
Gunpowder, Combustion or Autonomous Systems. The fix went into `effectArtUrl`, so every surface that lists
an unlock gets the resource art. When one surface needs different art for an unlock row, change the shared
lookup rather than the surface, or the surfaces drift apart.
