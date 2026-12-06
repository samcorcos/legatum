# Coast water painting (#935)

Image generation prompt (verbatim):

> Seamless top-down hand-painted gouache and watercolor map texture of calm sunlit shallow coastal water for a historical strategy game atlas. Soft, low-contrast brushwork in muted warm seafoam-turquoise and celadon-aqua tones (around hex #b8d4d2, RGB 184, 212, 210), with gentle horizontal-flowing shallow water ripples, delicate translucent watercolor blooms, subtle sandy-aqua sunlit shallows and slightly deeper teal-sage wisps. Fine visible bristle strokes and subtle watercolor paper grain distributed evenly across the entire square, including corners and edges, with no large dark or bright blobs. Strictly flat top-down orthographic cartographic wash; no land, no foam clumps, no boats, no fish, no hex grid, no vignette, no border, no text, no photographic glare.

Generated with Antigravity `generate_image` (Gemini image generation) on 2026-12-06. The 1024 px shipped texture (`texture-1024.webp`, quality 85 WebP, ~53 KB) is mean-graded to RGB `(186, 214, 212)`, contrast-scaled (0.85), and made seamlessly tileable via a separable 2-pass half-offset 160 px edge-band cross-fade so opposite edges blend seamlessly with no mirror artifacts. Loaded lazily on map draw (skipped in `?terrain=current`), sampled continuously in world space, and masked by the organic blurred Coast field (`shallowMask`).
