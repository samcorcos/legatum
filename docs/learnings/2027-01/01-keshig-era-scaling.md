# Moving a unique unit to a later era changes how its strength scales

On 2027-01-01, while moving the Keshig to Chivalry (#4988), we checked
`data::era_scaled`. The old bow value of 18 gave 17 ranged strength in the
Classical era. The same value would give only 16 in the Medieval era because
the game multiplies by 29/32 there, down from 24/26.

To keep the bow at the same share of the era’s melee strength, we scaled
its design value by 32/26 and rounded to 22. That gives 20 in play. We
kept the bow’s premium near 9% of the regular rider’s price by multiplying
164 Production by 204/150 and rounding to 223.
