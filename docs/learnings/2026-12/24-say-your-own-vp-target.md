# "First to hold N VP wins" is false when team sizes differ (2026-12-24)

A team's VP target is the solo target times its members, so one sentence can't state the win for everyone: a pair needs
20 while a solo rival wins at 10. Say what the viewer needs ("Hold 20 VP for 10 turns to win."), with the viewer's own
target, not `model.rows[0]`'s, which is the leader's. On the score track only a team at its own target stands on Win.

Test score screens with a pair against solo empires, the main mode: the track has 21 spaces instead of 11, so a tie at
0 VP stacked eight crests in one narrow column and pushed the sheet's last row out of a 1000x600 window.
