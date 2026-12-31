# Recursive AI can be researched again (#3766)

Recursive AI adds 10% Production, not 20%. Once every technology is known, an empire can research it again and again. Each step adds 10 percentage points, costs 1,510 Science and 10 Microchips, and stops the Science conversion until it is finished. For Egypt the bonus speeds up what its surplus Food builds. The older rules without Industry keep +20% and no repeat. New `Player::recursive_ai` (omitted until used) and `Event::RecursiveAiAgain`; `Order::SetResearch` starts a step.
