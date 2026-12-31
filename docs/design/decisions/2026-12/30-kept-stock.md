# Governors respect the amount you keep

On 2026-12-30, Codex chose this rule for [#4277](https://github.com/samcorcos/legatum/issues/4277). It updates the default of 10 in the [stockpile decision](30-stockpiles.md).

A Factory, Munitions Works or Chip Fab can start or be bought if each required input has enough recurring income or enough free stock above the amount you keep. Either source must exceed what other buildings already use in a turn, including those under construction. A Factory checks only Steel. With 50 Steel, no income and 100 kept, you cannot start a Factory. With a steady supply of spare Steel you can start one, but it makes no Machines until you have more than 100 Steel.

A governor uses the same check. Governors already leave buildings with a one-time material cost to you. They ask before starting a Forge. The Factory is the only building they choose that checks a supply of inputs. If it cannot start, the governor chooses another build or a project. When the amount kept prevents a governor from starting a Factory, the province panel shows how much you keep and how much is free. You can lower the amount in the stockpile even after losing your last Factory.

This follows [empire management principles 5, 7 and 8](../../principles-of-empire-management.md). You can leave a province alone without losing the materials you saved. You still decide when to spend them on a unit, an upgrade or a Forge, as [economy principles 2 and 4](../../principles-of-economy.md) require. Raising the amount later leaves construction already under way alone.
