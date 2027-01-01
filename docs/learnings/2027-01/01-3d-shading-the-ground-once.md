## 2027-01-01: Shading each ground pixel once saves too little on High

Where land overlaps land on the screen, the ground is shaded more than once for the same pixel. Drawing the depth first and shading only what is in front
looked like an easy saving (issue 3820). It was built four ways and nothing shipped. Graphics time saved on High, 1440x900, Intel UHD 770, at a coast,
inland, in the east and in the widest view:

| Version | Coast | Inland | East | Wide | Why it was not enough |
| --- | --- | --- | --- | --- | --- |
| 1. Read the picture's own depth, four samples a pixel | 4.3% | 4.0% | -0.8% | 14.6% | slower at twice the pixels |
| 2. A depth pass of its own, one sample | 10.7% | 15.7% | 14.9% | 23.2% | ridges lost their smooth edge |
| 3. The same, with the edges mixed in the shader | 5.8% | 13.7% | 8.4% | 20.4% | the mixing costs too much |
| 4. The same, with ridge pixels drawn again the old way | 6.8% | 11.2% | 10.3% | 19.6% | keeps the look, but misses the 10% mark at the coast |

- **Why it does not pay.** High smooths edges with four samples a pixel. An extra pass over the land, reading its depth, and keeping ridge outlines smooth
  cost about as much as the repeated shading they save. A coast has little overlapping land, so there is almost nothing to win there.
- Low has no such smoothing and saved 13 to 25%, but that would mean keeping two ways of drawing the ground. It was turned down for that reason.
- Look at a ridge against far land before believing a saving here. Version 2 passed on speed alone and was visibly jagged.
