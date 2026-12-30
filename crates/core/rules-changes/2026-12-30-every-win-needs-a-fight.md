# Every win needs a fight

A team that has never fought a rival cannot win (#4191). `GameState::fought` stores the teams that have. The VP countdown
does not start, the last capital does not win, and the turn limit does not rank a team before its first fight. A last
team left that never fought draws.
