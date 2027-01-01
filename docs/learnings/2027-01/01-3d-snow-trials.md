## 2027-01-01: Keep the irregular drifts and patches on the 3D snowfields

- Two blind comparisons on the same 15 views favoured the current snow (#4468). Both judges liked the irregular mix of drifts and exposed ground. Both disliked the green tint. If we revisit snow, try changing that tint alone.
- The first judge preferred the parallel drifts (A2) in 6 of 15 pairs. A2 scored 0.2 points lower on average. The drifts worked among hills and trees. Across open ground they looked like ploughed rows, crossed the hatching on remembered land and resembled shallow water under a territory tint.
- We also tried opaque brown heath in isolated patches (C). The sharp, rounded patches looked like mud stains. We dropped them before blind judging.
- A second judge preferred plain two-tone snow with broad blue hollows (C2) in 5 of 15 pairs. C2 scored 0.6 points lower on average. The snow looked clean but flat. The blue areas looked like ice, water or uneven lighting, especially inside borders.
- For off-screen comparisons, multiply the overlay’s RGB channels by alpha before passing it to `install_page`. Our transparent pixels kept their teal colour. The shader added it to the ground even where alpha was zero, so both versions looked wrong. Check the first master picture against a known view of snow, grass and sand before drawing the rest.
