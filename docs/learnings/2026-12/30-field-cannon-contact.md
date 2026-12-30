# Check the frames on both sides of a projectile hit (2026-12-30)

The trial movie for #4308 put impact exactly on a frame. That hid a problem with drawing a ball only while its flight fraction is below one. At 30 frames per second the last sample can be about 14 pixels short of the shield, more than twice the diameter of the new ball.

Show the ball at the endpoint for one thirtieth of a second while the burst starts. Check several offsets from the frame clock and a dropped frame. Use the same point for the burst. In the first trial the ball reached the shield but the ground burst still made the shot look wide.

Written by ChatGPT (OpenAI; agent: chatgpt)
