## 2027-01-01: playing the turn found a wrong forecast that reading the code missed (#4879)

- **Cause:** with Code of Laws a new city claims a tile in its second ring. The forecast chose that tile with the first ring still
  counted as unclaimed, so a deposit already taken pulled the claim toward itself. The real turn takes the first ring before it
  chooses (`plan.rs::next_claim_in_ring` takes the claimed tiles as `taken`).
- **Evidence:** `crates/wasm/tests/real_amounts.rs` founds the city in saved games, plays the turn and compares the yields.
- **Promise less instead of modelling more:** the forecast then copied the governor's boost, projects and the Science conversion to
  match the played turn. Each copy missed another rule (exported Production, the Royal Tomb, a second city founded that turn).
  Saying exactly what the number means, and counting only that, removed the code and the errors.
- **For the next such test:** compare the played turn with the meaning of the number, not with the city's whole income. Count every
  case that is not compared, with a checked reason, and assert the counts. Our first version skipped cases without saying so, and
  took a technology away after the turn to make the numbers agree.
