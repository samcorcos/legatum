## 2027-01-01: Battle events share the final health of their stage (#4949)

- A unit with 20 health took a 10 damage counterattack and a 35 damage flank attack together. Both events recorded zero health. Reading the first zero as the health before the second hit made the report show “−0 health”.
- A dead unit cannot fight in a later stage. When another battle records zero health for the same unit in either role, the report omits its individual health losses in either event order. The details still show raw damage.
- A positive health value from an earlier stage still caps a single lethal hit.
