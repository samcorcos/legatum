## 2026-12-27: the 3D Early Tank was pale because of its paint, not its shape

- Every large plate took its colour from one 64-pixel swatch of light tan, so the plates, straps and track shoes had nearly the same tone. The shape already had the straps and separate shoes. Dark straps and track runs beside a mid-brown hull show them again.
- A colour in `paint.webp` comes out darker and more orange on the map than on the sheet. The first try used the painting's own brown (92, 67, 38), and its blue fell from 38 to between 9 and 17. Start lighter and greyer, about (112, 89, 64), and compare the running game with the painting.
- A quarter of the sheet was empty. `tools/art/landship/build.py` paints joints, rivets, rust runs and mud there and lays them flat on the sides, roof and hull. The triangles do not change. Both levels of detail use the same paint, so it must hold for both.
- The script reads the first pack from Git at a fixed commit, so running it again gives the same files (checked with Python 3.12, NumPy 1.26.4, Pillow 10.2.0 and libwebp 1.3.2; another libwebp may pack the picture differently).
- 2026-12-28: from play distance it still read as one brown lump, as hull and tracks had the same brightness. The hull is now (152, 129, 93) and the shoes about (60, 48, 41): the gap in brightness is what shows at 2.4x, not the hue. A greener hull sank into the grass.
