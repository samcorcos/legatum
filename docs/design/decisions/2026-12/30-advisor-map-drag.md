# Keep the advisor still during a map drag (#4289)

At 1000×600 the world wonder card moved up 12 pixels as the player dragged the map. On a slow frame the 400 ms pause after camera movement could expire while the player still held the mouse button down.

Keep the existing placement rules for a moving map while the map canvas is pressed. The card still moves if it would cover the step’s target or selection. Once the player releases the button and the camera settles, the card can make room for city banners again.
