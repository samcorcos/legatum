## Check mission orders after every other order change (#4493)

The [earlier proposal](29-hard-ai-production-and-scouting.md) chose replacement builds. That could change legal orders in other cities. In the unchanged seed 31 research test, Sarai tried to start the Yam Relay Station after giving up its mission on turn 140. Check mission eligibility in order after the budget and difficulty passes. Remove just the orders the engine would refuse and let the city choose again next turn.
