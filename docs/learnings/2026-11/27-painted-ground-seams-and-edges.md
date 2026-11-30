# Painted ground needs detail at game scale and a separate extent clip

The procedural pass-3 colour fields blurred into a calm but airbrushed surface. Generated top-down paintings retained brush direction and edge texture at 36 px hex radius after grading to the existing terrain palette. A 96 px paired-border blend made opposite texture pixels identical without blurring the centre of the painting.

A wide blurred biome mask also carried ground colour beyond the explored perimeter. Keep a separate sharp union of explored open hexes for the final texture overlay, while feathering each biome mask only a few pixels. The comparison sheet must model both the narrow irregular edge and the exterior clip; otherwise it can hide the same halo it is meant to catch.

The mountain-bed preparation added a translucent six-sided fill behind each rock silhouette. It was visible as a tile-shaped patch when the sprite was inspected alone. Keep the beds transparent outside the rocks; check tile coverage separately rather than adding a geometric background to the art.
