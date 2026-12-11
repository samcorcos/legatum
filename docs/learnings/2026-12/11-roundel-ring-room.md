## 2026-12-11: A portrait roundel's rings take no layout room

- Cause: `.pf-roundel` draws its ink, paper and colour rings as box-shadows that reach 4px past its box, and box-shadows take no layout space. In the score ledger's column heads the rank numeral sat 1px above the box and the empire name 3px below it, so the outer ring cut through the numeral and touched the name at 1440x900.
- Fix: the ledger's head roundel gets 5px above and 7px below (4px and 5px in the short-window layout).
- Rule: wherever text sits directly above or below a `.pf-roundel`, leave at least 4px (plus the seal's overhang below) outside the box.
