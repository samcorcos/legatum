## 2026-12-28: The Bomber modelled on a real type (#3745)

- **Measure before shaping, even from a small plan.** The old Bomber looked like a B-25 but its body was 60% too wide and its length nearly equalled its span. `bomber.json` holds each real part in metres, `bomber.py` is written in metres, and the build fails when a size is off by 5%. A recognition plan of 400 by 700 pixels was enough.
- **Two drawings of one aircraft disagree.** The turret lay 1.6 m farther back on the side view than on the top view. Take a second plan for the parts it shares, and write down which reading was used.
- **A propeller's tip on a plan is its hub's dome, not its blades.** Blades placed at the tip hung well clear of the engine.
- **An aircraft's pack may have bones of its own after the first two** (turret, bay doors, bombs). `flight::prepare` keeps them, leans them with the aircraft, and plays a `watch` clip on them while it stands. Don't call that clip `idle`: the renderer would then play it from the pack and leave out the lean and the discs.
- **A thing that is dropped comes back unseen.** A spent bomb shrinks to nothing at the ground, jumps home at that size, and grows once the doors have closed. Between two rows at size nothing the jump doesn't show.
- **Keep a bay clear of the stand.** The stand's tip was drawn 2 units back and the aircraft moved forward, so the doors open ahead of it.
- Dark bands beside each engine, meant as soot, read as shadows across the wing at every zoom. A streak on one side of the nacelle reads as soot.
