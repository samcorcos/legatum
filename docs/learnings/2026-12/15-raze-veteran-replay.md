# Can the Swiss siege test the occupying veteran experiment?

The Khanbaliq replay in #1706 uses rules 143. At that time razing removed a city immediately. Since #1808, razing removes one population per turn. The Hard AI only credits a possible escape when the city can disappear this turn (`crates/ai/src/raze.rs`, `garrison_save_value`).

The first check for the historical starts at T108, T109 and T110 is therefore the population of Khanbaliq before orders. At population above one, weights 0 and 100 both give zero escape credit. The historical result for an immediate raze cannot establish a benefit under those conditions.
