## 2026-12-29: A weapon let go in mid-fall floats beside the hand (Refs #3745)

`falls` in `peoples.py` let every weapon go at row 9 of 40, while the man still stood. Hand and weapon then sank side by side. The Peltast's
javelin was up to 7.6 units from its grip and seemed to hang in the air.

- **Hold on until the hand is most of the way down, in the one pass that solves the arm.** `falls(held=(go, land), d=...)` moves the grip, the release and the
  landing together. The Peltast lets go at row 21, with the hand still falling. By row 25 the javelin lies still and the hand has finished
  turning; it then only follows the chest, as before. Moving the release alone fails: the hand has eased off long before. No second pass over
  the finished arm was needed.
- **The weapon has to lie still before 0.66 of the clip** (row 25.7 of 40), where the board starts to fade and sink the fallen. The first try moved
  on to row 28 and its butt slid 1.8 units over the grass.
- **Watch the wrist.** Held at the standing angle, the javelin bent it to 70 degrees, and the empty hand then turned 33 degrees in one row. With the
  head tipped up to 46 degrees as he goes down (`d`), that is 40 and 22.
- **Measure from skin to surface.** The distance between two grip points also grows when a shaft slides through the fist. The Eagle Warrior's was
  4.4 units while his club still touched the hand. And follow every bone of the thing: the Warak'aq's sling hangs 15 units below the hand on
  three more of them, and would go into the ground if he held on as long.
- The Gaesatae's spear has the same fault and still lets go at row 9. A unit that doesn't pass `held` keeps its old fall to the byte.
- **The new javelin late in his throw is another fault.** It stays in the hand there, but grows from nothing over three rows (0.76 to 0.81).
