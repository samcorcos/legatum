# 2026-12-31: Take goods when the order is given, not when the turn ends (#4641)

A sale at the world market showed 143 Gold for 50 Iron and paid 0. The market took the goods at the end of the turn, and by then a Forge next in a city's queue had set the same 50 Iron aside. Validation could not see it: the Forge starts only when the build before it finishes.

The goods now leave the stockpile with the turn's other purchases (`market::take_sales`), on the same state that validation checks. Anything an order promises has to be taken at that point. If it is taken later, every phase in between can take it first.
