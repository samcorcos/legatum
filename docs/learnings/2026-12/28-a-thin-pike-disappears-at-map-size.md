# A pike painted at its true thickness disappears at map size (2026-12-28, #3808)

- A thin level pike falls under half opacity at 45 px, partly or wholly. The lookalike check then measures a different outline: the same painting passed with a very thin shaft (no pike left), failed with a middling one (half the pike left, taken for the Barbarian Musketman) and passed with a thick one. Judge the 48 and 64 px files by eye, not only the score.
- Given a picture with a thickened shaft and asked only to clean it up, the image tool painted the shaft thin again, both times. Widening the painted shaft across its own line in code, leaving the columns under the fists alone, took one step.
