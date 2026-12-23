# An attack queued with Declare War read "Move to"

Date: 2026-12-23
Issue: #2813.

`describeOrder` asked the plain view whether the target was at War. A War declared this turn still reads as Peace there. It now takes the turn's orders and looks at the target through `withQueuedWars`, as the forecast and the target tags do. Pass the orders wherever a list or card describes a unit's move.
