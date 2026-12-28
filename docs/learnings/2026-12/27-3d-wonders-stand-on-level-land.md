## 2026-12-27: what stands on level ground needs level land round it

- **What was wrong:** a faint raised hexagon showed round Uluru and at the foot of both falls on the 3D map. A wonder's shape starts from
  one height at its hex's side, but open land rolls up to a unit and a half above or below it. The whole difference was made up
  in the last two units inside the hex, which is a step that follows the hex's outline.
- **What changed:** `land.rs::risen` brings the open land level over about six units outside the hex, a little further in some places
  (`wonders::level`). Hills and mountains beside a wonder keep their shapes. The land only levels for a wonder the seat has found,
  because `Near` holds no others.
- **The reach has a limit:** land is worked out again only within `NEAR` (44 units) of a hex that changed. Anything a wonder does to
  the land beyond that would depend on the order in which hexes were seen.
