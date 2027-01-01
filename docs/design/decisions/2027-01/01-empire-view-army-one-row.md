# In the Army section a type and its button share one row

2027-01-01, [#5128](https://github.com/samcorcos/legatum/issues/5128), part of [#4798](https://github.com/samcorcos/legatum/issues/4798). Behind `?empirezoom=1`, off by default. The issue asks for at least 7 types at 1000x600 and 3 on touch; the details below are Claude's choices. This replaces what `01-empire-view-rest-a-whole-type.md` says about the line under a type.

- **The button that rests a type stands in the type's own row, beside the number that wait:** "3 [Fortify]". After the click the row reads "✓ 3 [Undo]", in the same place. Waiting is now the last column.
- **The button has a number only when it covers fewer units than wait:** "3 [Fortify 1]". The line under the type says why the others are left ("2 near an enemy need your orders."), before and after the click. A type with nothing left out has no such line.
- **What an order does is in the button's tip, and under the type once it is open.** The orders have the names their unit cards use. A touch screen has no tip, so there the open type says it.
- **Aircraft keep the button on a line of its own:** "Air superiority" and "Wait for target" don't fit in the row, and another name for the same order would confuse.
- **An upgrade nothing can pay for is one short line:** "To Early Tank: needs 20 more Machines". What it gains, for how many it is short, and the units that are in the wrong place or have other orders show once the type is open. When some can upgrade, the button's tip also names those last two reasons.
- **Nothing above the table repeats it.** "20 units need orders" is gone from this section, and so is the heading "Needs you this turn"; a promotion keeps its row. The number of units is the heading of the first column. Army points and "All columns" share a line.
- **Each button has a name of its own for screen readers:** "Upgrade all 4 to Fighter, Biplane", "Undo 3 upgrades, Musketman".

Measured with the save of turn 276 (7 types, 20 units set to wait), whole types on the screen with all their lines: 7 at 1000x600 with a mouse (3 before this change) and 3 on touch (1 before), with the name of a fourth. It is the same before and after the click.
