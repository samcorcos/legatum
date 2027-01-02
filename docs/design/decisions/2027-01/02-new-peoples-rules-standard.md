# 2027-01-02: Byzantium, Russia and the Celts: the new rules are standard

**Decision (Sam, 2027-01-02, [#5343](https://github.com/samcorcos/legatum/issues/5343)).** About the setup option "New rules for peoples" (Beta): *"can we not do this in beta? these should be integrated into the normal civs"*.

The setup option (`RuleExperiments::peoples_test`) is removed. Everything it turned on is now the only rule in every game:

- **Byzantium ([#5298](https://github.com/samcorcos/legatum/issues/5298)):** every other Byzantine city sends half its Production and half its surplus Food to the capital each turn (`capital_supply.rs`), and the capital works, buys and improves owned land up to 5 tiles away.
- **Russia ([#5296](https://github.com/samcorcos/legatum/issues/5296), [#5308](https://github.com/samcorcos/legatum/issues/5308)):** land soldiers cost 25% of the listed Production and Gold and fight at −20% strength. The Conscript replaces the Musketman (two units for one price, 2 population from a city of at least 3, two lots of materials). The Cossack and its homeland bonus are removed; Russia builds ordinary Cavalry.
- **Celts ([#5295](https://github.com/samcorcos/legatum/issues/5295)):** Celtic cities cannot train or buy land soldiers and instead hire them with Gold at barbarian camps on Celtic land or within 3 tiles of a Celtic city (`hire.rs`). Feeding the warbands (6 Gold a turn per camp) and Raise the Warbands (`Action::CallTheWild`, `GoalRule::Wild`) are removed; "Break the tollgates" asks for a soldier hired at a barbarian camp and a second raid.

Supersedes the beta/opt-in staging in [02-new-rules-for-peoples-test.md](02-new-rules-for-peoples-test.md) and [02-celts-hire-at-camps.md](02-celts-hire-at-camps.md).
