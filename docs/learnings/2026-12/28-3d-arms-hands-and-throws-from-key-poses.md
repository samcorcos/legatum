## 2026-12-28: Arms, hands and throws made by script

- **Build the arm on its joints; don't bend the old one.** The four people units had arms frozen in one pose. At full reach the shoulder
  collapsed and the hand floated off the weapon. `tools/art/tabletop/units/figures.py` lofts a limb round shoulder, elbow and wrist, closes a
  fist round the grip, and solves the arm from where the hand should be.
- **Key the hand, not the joints.** A strike is a few places of the hand, counted from its own shoulder, the weapon's direction, and turns of hips and chest.
  Hips lead, chest follows, arm last, release at 0.35. A new throw is then a table of about ten lines.
- **Don't ease between two opposite rolls of a grip.** It turned the Eagle Warrior's hand by 163 degrees in one row. Key a path that has one
  way round, then measure the largest turn from row to row.
- **"Unused" paint may belong to the stone.** Blanking what no figure shows made the files smaller, and wiped the ring on the unit's base, whose
  paint is at the bottom right of the sheet. Only the old and new pictures side by side showed it.
- **Judge the paint at play size too.** Finely mottled eagle feathers looked right close up and went to mud on the map until the browns were
  lighter and the feather edges paler.
- **Measure where a fallen man ends.** The old falls stopped 3 to 9 units up, shield and foot in the air, and slid 5 units after landing.
  From above the shadow barely gives it away. Print the lowest corner of body, heels, shield and weapon in the last row.
- **A shape can vanish without an error.** The sling's stone was turned about the same axis its frame leaned on, so every triangle had no area
  and was filtered out. The sling flew empty through a whole review of sheets, because the grey stones in the bag looked like it. A part
  without a surface now stops the builder, and `tools/art/tabletop/test_sling.py` follows the stone through the cast.
- **Dark spikes on bent cloth: draw it alone before blaming the lining.** The Peltast's cloak showed jagged dark patches after his throw. A lining
  coming through was the first guess and was wrong. They stayed with the cloak drawn alone, in one layer, one colour and with every normal the
  same, so only the cloak's own shape was left: long, uneven triangles that crease and shade each other where chest and cloak bones share them.
  An even grid with the shares spread over nearly half its length ended it. The same change ended the specks at his hem.
- **A garment remade as a grid beats a mended one for the far copy.** The coarser copies keep the same folds at fewer places, so their outline agrees.
- **Judge a headdress from the game's tilt.** At lean 50 a point ahead of the face drops on the screen by 0.64 of its reach and rises by 0.77 of its height.
  The eagle's upper beak has to rise about as much as it reaches, or it covers the eyes. Large pale-ringed eyes and a yellow beak carry the bird at play size.
