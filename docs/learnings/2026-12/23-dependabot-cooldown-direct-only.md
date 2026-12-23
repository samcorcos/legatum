## 2026-12-23: Dependabot's cooldown does not hold back indirect crates

- **Cause:** the 7-day `cooldown` in `.github/dependabot.yml` delays only the crates our manifests name.
- **Evidence:** the resvg, tiny-skia and miniz_oxide update (#2659, opened 2026-12-23) also locked two crates we don't name at releases under a week old: `fearless_simd` 1.4.0 (published 2026-12-21) and `kurbo` 0.13.2 (published 2026-12-17). #2665 holds them at 1.3.0 and 0.13.1.
- **What to do:** when reviewing a cargo update, check the publish date of every version that is new in `Cargo.lock`, not just the ones in a `Cargo.toml`. Put a too-new one back with `cargo update -p <crate> --precise <version>`. A later plain `cargo update` can bring the newer release back.
