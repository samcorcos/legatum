# Mali enters Beta as an Advanced faction (2027-01-02)

Refs [#5329](https://github.com/samcorcos/legatum/issues/5329).

**Decision (maintainer, 2027-01-02).** Of four lesser-known historical Advanced faction candidates pitched (Mali, Bohemia, Ethiopia, Poland-Lithuania), Sam approved **Mali** because its strategic-deposit rule fundamentally alters how the player must play all game, and rejected Bohemia, Ethiopia, and Poland-Lithuania as not fundamental enough rule breaks:

> "The Mali one definitely counts as a rule break. no native production of strategic deposits, so must use gold to trade on world market or with other civs is a real game break. Let's build that one. none of the other ones are real rule breaks."

**Rules (following Claude Opus 5.6's design review on #5329):**

- **Status:** Advanced people (`tier: 'account'`), `beta: true` (visible `Beta` tag in the faction picker; excluded from `'Random'` and default lobby fills until out of beta).
- **No Strategic Extraction (Drawback):** Strategic deposits inside Malian territory yield `0` raw strategic material (while still depleting normally as they are dug). Mali supplies strategic materials via the World Market (standard 115% buy markup), direct deals, or battlefield loot.
- **Gold of Bambuk (Strength):** Every unit dug from an active, unpillaged, unblocked, unoccupied Malian strategic deposit pays Gold at `market::base_price` (Iron `4`, Niter/Coal `6`, Oil `8`, Silicon `10`, scaling with Steam Power and Electricity), shown on its own Gold breakdown row outside city Gold.
- **Sankore Madrasa (replaces University at Education):** `+4 Science`, plus `+1 Science` per working strategic deposit on the city's land (up to `+3`).
- **Mandekalu Cavalry (replaces Knight at Chivalry):** Killing an enemy unit awards Mali that unit's strategic and manufactured material costs as loot (`Event::MandekaluLoot`, private).
- **Great Deed — *The Great Hajj* (`GoalRule::Hajj`, Medieval slot 2-1):** Runs 10 consecutive turns in the mission's city (requires at least one eligible met rival who can hold Gold). While active, all Gold earned by Malian cities and deposits is split equally among eligible met rivals (excluding teammates and no-Gold empires such as the Inca), while Mali still pays upkeep. Losing the mission's city ends the deed.
- **Ablation:** Split into five independent `FactionRule` switches (`MaliNoExtraction`, `MaliDepositGold`, `MaliMandekalu`, `MaliSankore`, `MaliGoal`).
