# VP can't be compared between teams with different targets (2026-12-24)

> The score game this mentions was Blitz, removed on 2026-12-29 ([decision](../../design/decisions/2026-12/29-remove-blitz.md)). `vp_race` and `final_race` went with the phone app the same day ([decision](../../design/decisions/2026-12/29-mobile-removed.md)). The lesson about comparing VP between teams still holds.

A team's VP target is the solo target times its members, so the race ranks by progress toward each team's own target. A
sentence that subtracts VP after ranking by progress goes wrong when a solo team leads a pair: 6 of 10 is ahead of 11 of
20, and the web's score check said "You lead by -5 VP". In Rust the same subtraction on `u32` panics in a debug build.
Give the gap only when it is positive, and name a target that isn't the viewer's.

Rank with `legatum_client::diplomacy::race` (living teams, as the web's `buildTracks`), or `vp_race` where a score game
must still rank by VP. The end screens use `final_race`: the same ranking with the eliminated teams kept, as on the web.

A drawn track has the same trap: crests placed by VP put a pair at 11 of 20 ahead of a solo team at 6 of 10. Place a team at
its share of the viewer's target and show its own score beside the crest (`scoreCheckCards.ts::trackFor`).
