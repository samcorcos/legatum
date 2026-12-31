# 2026-12-30: cutting videos to the music, and ffmpeg traps that cost frames

From building `docs/media/src/video.mjs` (#4417).

- **"Eclipse Legion" (`music/atlas.m4a`, CC0) runs at exactly 120 beats a minute from 0.0 s.** Every whole or half second is a beat and every even second is a bar. The biggest drums are at 92, 104, 120, 170, 178 and 202 s. The one at 202 s is the last, and it rings out for about 4 s, so an end card that lands on it needs no artificial ending. `sound.mjs hits` finds these in any track.
- **To shorten a track, cut between places that sound alike.** At 126 s, jumping to 170 s keeps the same notes and the same beat.
- **A still picture reads as 25 frames a second.** `setpts=N/60/TB` alone rounds to that rate, so a 60 fps video had an end card at 25 fps. Set `settb=1/60` first. The file looked normal; only counting frames showed it, and the builder now counts them.
- **`overlay` with `eof_action=pass` does not draw a layer on that layer's last frame.** The caption vanished for one frame before every cut. Give the layer one frame more than it needs.
- **Encode each shot once and join the files without encoding again.** One long filter graph over 60 s of 2560x1440 took more than ten minutes, and any change repeated all of it. Now a change rebuilds only its own shots.
- **Whole-number speeds only.** 1.25 times speed at 60 fps skips one frame in five, which shows as a stutter in a camera move.
