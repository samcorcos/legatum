## 2027-01-02: Track camera motion during the bubble animation and apply the pan hold on every placement path (#5473)

At 820×1180, opening a city right after Turn 117 loaded occasionally left the advisor speech bubble over `.city-panel`
past the 500 ms post-pan window, and fixing panel overlap during a pan initially caused touch drags at 961×600 to creep
along with moving city banners.

- **Track the camera before returning on `getAnimations()`.** The bubble's 380 ms `advisor-says` opening animation
  caused `measure()` to return early before reading `mapViewport()`. Whenever a camera glide stopped before that
  animation ended, the first post-animation frame saw a stale camera and started a fresh 400 ms `panning` hold from the
  animation's end time instead of the camera's actual stop time. Reading the camera first keeps the hold tied to real
  camera motion.
- **Check HUD panels during the animation and pan, without breaking the pan hold.** Opening `.city-panel` under an
  animating or panning bubble should clear the panel immediately rather than waiting 400–800 ms, and `dock-foot` should
  wait for `!was.beside && !panning` so it measures the ordinary card width at rest instead of collapsing mid-pan.
- **Keep the panning hold outside the `else if` branch.** Once `panels` are checked while panning, an ordinary card at
  `> 960 px` that overlaps a non-kept panel such as `.minimap` skips the initial hold. If the centre column still fits
  `every` and clears `kept` panels, execution skips the `else if (!slotFits(every) || underBanner || coversPanel)` edge
  search too. Placing the fallback pan hold after that `else if` keeps the card steady on every path instead of
  following city banners frame by frame during a drag.
