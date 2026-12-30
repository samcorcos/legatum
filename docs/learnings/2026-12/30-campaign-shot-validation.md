# Test campaign orders on the second turn

In the first #4171 combat lab run, an eight-unit army returned control after
one turn against a city that direct orders took in two. The previous turn's
shots had spent the archers' movement. Checking their remaining movement
rejected a whole candidate when one archer tried to fire again.

Core restores movement before it applies the next turn's orders. Reset the
local arena for that turn. Check visibility and the ranged forecast on the
real seat view so an arena terrain approximation cannot grant a shot.

After that change and restricting the continuation to the roster, the army
took the city in two turns with no losses. That run still failed the test.
Only one plan reached evaluation. Record the number of distinct alternatives
alongside outcomes so a direct attack cannot pass as a successful search.
