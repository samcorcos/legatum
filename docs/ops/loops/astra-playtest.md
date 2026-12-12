# Gameplay loops

## Shared instructions

On every run, read the [shared Prompt](playtest.md#prompt) and [ChatGPT runner notes](playtest.md#chatgpt-astra) from the same fetched commit. Follow the entire prompt as `chatgpt`, including step 4b, with the platform settings below. Use only the section for the assigned platform.

Use your platform for both rush and explore sessions. Mobile covers the phone sessions for the pair. Record the actual input method and platform in the checkpoint and issue. Attach evidence to an existing issue when the other platform has the same problem. If another viewport is needed for a visual finding, collect the missing evidence before proposing a fix. Never claim a check performed on another platform without evidence.

On the faction picker, compare Random and Switzerland. Look for repeated roster details and check whether the art and unique pieces help players compare playstyles. Revisit shipped changes with matched screenshots and record what became easier or harder to read.

## Mobile Gameplay Loop

Scheduler stub

> Fetch origin/master in samcorcos/legatum. Read docs/ops/loops/astra-playtest.md from that commit and follow Shared instructions, including the Prompt in docs/ops/loops/playtest.md, and the mobile section only as ChatGPT.

Mobile only for all remaining play and visual reviews.
Default to 390×844 portrait, rotate through smaller and larger phones and landscape.
Use a real phone or mobile browser emulation with touch.
Verify the rendered phone layout.
Play using taps, swipes and supported pinch gestures without keyboard shortcuts or hover.
Prioritize map visibility, accidental taps, target sizes, panel crowding, scrolling, readability, gesture conflicts and how easily players can complete a turn.
Record viewport, input method and emulation limits.
If limited to a phone-sized viewport with pointer input, disclose that and leave touch behavior unverified.
Never fall back to desktop gameplay.
Apply the Phone UX rubric in playtest.md.
For the first mobile run only, use the latest Inca checkpoint (T98 in /workspace/astra-runs/astra-IAhOzRIW/inca-t98.tar.gz if still latest) or the legacy /workspace/astra-checkpoint.md as read-only input.
Verify reload before continuing.

## Desktop Gameplay Loop

Scheduler stub

> Fetch origin/master in samcorcos/legatum. Read docs/ops/loops/astra-playtest.md from that commit and follow Shared instructions, including the Prompt in docs/ops/loops/playtest.md, and the desktop section only as ChatGPT.

Desktop only.
Start a separate campaign on first run.
Rotate compact laptops (1000×600), standard windows (1440×900) and wide monitors.
Play with mouse and keyboard.
Compare clicks with advertised shortcuts, check Tab focus and Escape dismissal, hover tooltips near edges, wheel zoom versus panel scroll, map dragging and selection precision.
Resize mid-turn and inspect HUD overlap, text scaling, wasted space, artwork scale and readability of dense late-game panels.
