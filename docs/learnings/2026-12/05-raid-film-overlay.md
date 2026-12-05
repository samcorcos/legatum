# A film inside the moment lane needs the takeover wrapper (2026-12-05)

`Cinematic` (`.et-cine`) is `position: absolute; inset: 0`, so it fills whatever positioned parent it sits in. Rendered
straight inside `.moment-lane` it collapsed to the lane's size and Playwright reported it "hidden" although it was in
the DOM. Wrap it the way `PeopleIntro` does: `<div className="era-takeover … filming">`, which is `position: fixed; inset: 0`.

A once-per-game flag read live inside the moment batch would reshuffle the cards while the film plays (it is marked
seen as it starts). `CelebrationProvider` reads it once per report (`raidFilmOk`) instead.
