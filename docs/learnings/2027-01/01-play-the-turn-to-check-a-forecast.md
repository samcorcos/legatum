## 2027-01-01: playing the turn found a wrong forecast that reading the code missed (#4879)

- **Cause:** with Code of Laws a new city claims a tile in its second ring. The forecast chose that tile with the first ring still
  counted as unclaimed, so a deposit already taken pulled the claim toward itself. The real turn takes the first ring before it
  chooses (`plan.rs::next_claim_in_ring` takes the claimed tiles as `taken`).
- **Evidence:** `crates/wasm/tests/real_amounts.rs` founds the city in saved games, plays the turn and compares the yields.
- **For the next such test:** skip a city whose tiles an enemy entered or a neighbour claimed that turn, and the turn that
  finishes the last technology, which also converts Science. Those differ for reasons the forecast does not promise.
