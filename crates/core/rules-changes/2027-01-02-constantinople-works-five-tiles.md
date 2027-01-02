# Test rule: Byzantium's capital works land up to 5 tiles away

Off by default, with the setup option "New rules for peoples" (#5298, `RuleExperiments::peoples_test`, `capital_supply::reach`). Byzantium's current capital works, buys and improves land it owns within 5 tiles. Every other city keeps 3. A tile stays with its city while that city can reach it. Without the option nothing changes, and the save shape does not change.
