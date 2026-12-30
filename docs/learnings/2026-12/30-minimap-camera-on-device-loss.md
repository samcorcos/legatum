## A minimap resize can move the camera after device loss (#2819)

At 1000×600, the camera stayed put on the first 2D frame after device loss but moved while 3D restarted. Removing the turn and tilt buttons shrank the minimap by 35 pixels. The selection observer then waited 420 ms and moved Athens clear of the minimap and mission panel over 300 ms. A unit dock can resize in response to the same change.

A map drag cancels the opening glide. Panel changes used to schedule a new glide even after that drag. Preserve manual framing until a new selection or focus, and still check the selection when the viewport changes. The hosted device loss test compares the camera after the delay and glide in each mode.
