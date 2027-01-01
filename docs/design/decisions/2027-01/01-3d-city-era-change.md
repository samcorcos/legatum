# Keep a city visible while its new buildings load

On 1 January 2027, the 3D map review found that Rome disappeared for a quarter of a second
when its empire entered a new era ([#4933](https://github.com/samcorcos/legatum/issues/4933)).
The map briefly showed the painted city, then bare paving, then the new buildings.

Keep the old buildings and Walls while the new model downloads. Once it arrives, use the
usual construction dust to hide the change. The new city can grow and gain Walls in the
same turn. If the download never finishes, the old city stays in view.

This affects the drawing alone. Damage still shows immediately. A capture, a different
city on that tile, or a razed city cancels the pending change. Changing seats also cancels it.
Going back to a turn with the same pending city keeps its old buildings until the
new ones arrive, then shows them without construction dust.
