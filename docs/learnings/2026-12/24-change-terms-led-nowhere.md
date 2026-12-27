## 2026-12-24: The phone's "Change terms" could never change the terms

- **What happened.** On the web's phone layout, an offer from another empire had a Change terms button. It opened the deal table with every agreement off, because their offer was still open.
- **Cause.** Core allows one open offer between two empires (`diplomacy::check_order`), so there is no counter-offer. The peace-talks plate left the button out for that reason (2026-11-27). The phone spec asked for `Counter`, and the tests only checked that the button was there.
- **Fix.** The button was removed from the sheet and the spec; rules 178 (2026-12-27) made counter-offers possible and it came back as Counter-offer. A test for a button that opens something should press it and check that something can be done there.
