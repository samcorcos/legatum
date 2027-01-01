# Comparing aircraft finishes in flight (2027-01-01, #4946)

Give each aircraft a fresh ID when staging consecutive passes on a frozen
clock. If a pack is late, the renderer keeps the sprite for the rest of that
pass to avoid changing shape in flight. Changing the type on the same ID
without a frame between passes can leave the next aircraft using a sprite
too. Let the pack load, then start a fresh pass before comparing paint.

Check for a cast shadow and the right engine and wing shapes. A silver
sprite over fields once made a camouflaged 3D bomber look easy to see.
