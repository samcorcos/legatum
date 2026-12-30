# Strategic resources pile up and are spent

**Date:** 2026-12-30 (maintainer, [#4200](https://github.com/samcorcos/legatum/issues/4200)). Replaces the 2026-10-19 decision that resources are a supply with no stockpile.

**Decided by the maintainer:**

- **Save up, then spend.** "a supply version that's more like civilization six, where you accumulate them and then you use them [...] It might be, you need 10 iron to build it and you have to have saved up to 10, which means that we can trade now bulk values instead of per turn values that just disappear if you don't use them."
- **Income stays about what it was.** "Could be the same as it is today."
- **For every game, with no switch.** "Don't make it a beta. Just make it implemented into the game."
- **No cap.** "I don't want there to be a cap on how much you stockpile."
- **A market comes next**, with a price for every resource and good ([#4202](https://github.com/samcorcos/legatum/issues/4202)).

**Chosen by the agent:**

- Whatever used 1 supply costs 10 of that material once. An upgrade pays only for materials the old unit did not use.
- A build sets its materials aside when it starts, spends them when it finishes, and returns them if you switch away. Purchases and upgrades pay at once.
- Finished units and buildings use nothing, so nothing goes idle or fights unsupplied. This also follows the 2026-10-18 decision that Iron and Coal may pile up with no unit upkeep.
- Steel, Munitions, Machines and Microchips pile up too. Works leave 10 of each material in stock, so there is always something to build with or sell. The player can set a higher or lower amount for each material; without that, Factories would use up all Steel above 10 and nobody could save it for units.
- Removing Siege returns its 10 Steel, so the order still does something. Upgrading a unit with Siege into an Industrial one, which has Siege built in, returns nothing: the Steel was spent on Siege the unit has used since.
- A Factory needs Steel coming in, or more than 10 in stock. It does not wait for Oil, because it adds Production before Combustion.
- An open offer does not stop you spending what it promises. The deal then fails when it is due, and the report says why.
- A Munitions Works or Chip Fab can be started or bought only when it has spare inputs. For each input, the income a turn or the free stock above 10 must be more than the empire's other works take in a full turn, counting works still being built. A Factory's Steel follows the same rule. A good counts as income only as far as its own inputs come in too: Steel made from Iron that is only in stock stops when that Iron runs out, and it would make the answer change with every order that spends or keeps Iron. This is the ruling in #3967 (no processing capacity ahead of its inputs) in stockpile form; it covers #4158. Running out after work starts does not cancel the build.
- A deal moves a lump once, when it is signed. It still needs a trade road. The 30-turn resource leases are gone; Food and Gold a turn stay per turn.

**What it costs.** Losing a deposit no longer weakens an army that already stands. It stops you replacing what you lose. That is softer than Principle 4 of the economy charter ("let shortages hurt"), and it follows from the request. A seller also has no hold on a buyer once the lump is delivered (Principle 6), and a stockpile cannot be raided or captured (Principle 5).
