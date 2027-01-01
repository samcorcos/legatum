# The buttons on an offer start faint (2027-01-01)

For about a quarter of a second after a negotiating table opens, its buttons take no press and are drawn at half strength (`app/src/negotiation/guard.ts`). A test that reads a button's colour from a screenshot in that time finds a contrast of about 3, though the button is easy to read once it can be pressed.

Before reading its colour, wait until the button has no `aria-disabled` and its opacity is 1.
