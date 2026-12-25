# Retired helper scripts removed (2026-12-25)

- **Check callers file by file before deleting tooling.** Most of the "unused" list in #3160 was used somewhere. `build-pgo.sh`, for example, looks finished but is still the fastest simulation build.
- **`scenario-cut --state` also ran the rules-25 repair on positions that didn't need it.** It never looked at the version of an extracted state, so a current position could gain technologies its empires had not learned. The repair is gone, and `scenario-cut` leaves technologies alone.
- To repeat a report whose script is gone, take the script from commit `4c53d5726`.
