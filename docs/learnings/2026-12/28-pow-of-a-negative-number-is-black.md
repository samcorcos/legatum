# `pow(x, 2.)` in WGSL turns a piece black (2026-12-28)

WGSL does not define `pow` for a base below 0. Some drivers return the square, others no number at all, and one such term
turns the whole piece black, even when it is then multiplied by 0. In Chrome on an Intel chip the 3D Ancient Ruin stood
black because of its gleam, while the native drawing tests on the same chip passed. Write `x*x` for a square. Look at a new
effect in a browser too: the native renderer compiles the same shader in another way.
