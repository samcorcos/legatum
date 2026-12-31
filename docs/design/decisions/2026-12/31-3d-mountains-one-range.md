# Mountains side by side on the 3D map read as one range (2026-12-31)

**Decision (user).** "The mountains should feel more contiguous. I've never seen a mountain range that looks like 5 largely disconnected
peaks." Issue #4468.

**What it means (lead).**
- **One ridge.** A real crest joins two mountains side by side. It dips to a pass off its middle, with lesser tops on the way and spurs
  down both sides. No long stretch of it is level.
- **One leads.** Of any three mountains that touch, one leads and stands clearly higher, and the other two differ in height. The crest
  between those two is low, so the valleys inside a group run out over it. The floors slope away from the leading summit.
- **One foot.** The notch where two mountains meet open land is filled, so the range has one outline. The foot runs out in low
  spurs, and grass or sand climbs the gullies between them. Mountains that only touch the same two hexes are joined by low,
  scattered foothills.
- **Ends fall away.** The last mountain of a range slopes down from the others.
- **A Hill beside a mountain is its foothill.** A narrow ridge comes down from the summit to the top of the Hill, with stone on the
  mountain's side and the Hill's own ground on the other. The place where a piece stands keeps its shape.
- **Seven forms** (broad, sharp, leaning, two tops, crooked, low, bent). No two mountains side by side have the same one.
- **The stone's colour follows the form:** pale on ribs and edges, dark and cool in the gullies, with a few long beds. No patches. It
  drifts with the climate and stays close to one colour, so that a range that crosses from Plains to Desert stays one range. Snow
  lies on the highest tops, and lower down in cold country. Large rocks still mean a deposit.

**Lone mountains keep their earlier look (lead).** The review panel (panel 109) preferred the new ranges but not the new lone mountains, so a
mountain with no other beside it that the seat knows of keeps the shape, paint and snow it had. It joins the range when the other is
found, and not before. Lone mountains get their own redesign later, which replaces `lone.rs` and `lone.wgsl`.

**Kept.** A Mountain is never mistaken for a Hill. Nothing rises where a piece stands or on a river. Unknown land counts as flat. The
foot reaches up to 11 units past its edge between two pieces and up to 20 at a corner of the hex.

**Replaces in part** `27-3d-mountains-are-ranges.md`: how far the foot reaches, and that a Hill beside a mountain keeps its own ground. It
now has the mountain's stone on the side toward it.
