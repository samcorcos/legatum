## 2026-12-27: a gun shield on the 3D board needs a bridge over the barrel

- The Howitzer's two shield plates were wider apart than its wheels and joined by nothing, so they read as loose boards. In the painting the shield is one plate that stands between the wheels, with a shallow notch at the top. A deep notch over a tall opening looked like a goalpost; closing it to about 1.4 map units made it one plate.
- The whole gun hangs on one bone, so the recoil moves shield, barrel and carriage together. Clearance measured in the standing pose holds in every pose. The barrel, cradle and recoil cylinders keep 0.44 units from the plate, and the wheels at least 0.39.
- `python3 tools/art/howitzer/build.py` reads the first pack from Git and rebuilds both levels byte for byte (NumPy 1.26.4). A pack's shading (the fourth number of each direction) is baked, so a new part must also correct the shade its neighbours were given by the old one. Cast only the rays the change can affect: that took the build from two minutes to about ten seconds.
- Check triangle winding on the lighter level too. A four-sided rivet is steep enough that a test against its first side turns the opposite side inside out.
