# Test an optional 3D view in the shared map renderer (2026-12-21)

**Decision.** Keep 2D as the default and fallback. Test a 3D display setting on desktop web first. Use the shared Rust renderer in `crates/render` so native phones and desktop can reuse the same assets and drawing code. The standalone browser study is for measurement and art direction only. It will never ship as a separate map engine.

**Why.** The maintainer wants “a setting I can toggle on that makes the game 3d” and wants to avoid maintaining platform forks. The previous map doubled the work of keeping every feature current. A different camera and models should cost us art and rendering work once, with the same game underneath.

**Shared input.** Both views consume one draw input containing the current seat's `PlayerView`, visible events, camera focus and scale, selection, previews, overlay anchors and playback time. Project and pick through the same hex coordinates. Decorative height, lighting and level of detail never change an order, forecast or pick. Keep visible units and actionable tiles readable through occlusion. Reveal nothing extra through fog, even during playback.

**Before expansion.** Require live art and UI review, sustained 60 fps on the target Mac, and a follow-up design review of the evidence from #2351. Stop expansion and address misses in the study. Revisit the design if parity requires a second implementation of map features. Keep the experiment hidden until the shared renderer works on web and parity is verified.

**Before release.** Test both views against the same saves in CI for identical visible hex sets, picks and overlay targets. Check attack forecasts, mid-turn switching, forced failure and recovery. Verify the default loads no 3D payload under the existing hosted security policy. Document the setting in the Guide. Review new map features against the shared input first. If 3D falls more than a release behind, hide the option until it catches up. Keep shipping 2D improvements.

**Supersedes** the [December 2 decision](../2026-12.md) only for this shared-renderer experiment. Follows the [native client plan](20-native-client-plan.md).

Issues #2351 and #2353.
