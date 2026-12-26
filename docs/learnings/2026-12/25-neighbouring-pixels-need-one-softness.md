## 2026-12-25: Thin shadows break into dots when each pixel chooses its own softness

- Each pixel looked for the shadow's caster with a few scattered reads. A spear is thinner than the gaps, so one pixel found it and drew a soft edge while the next drew a sharp one. More reads, a larger bias or a sharper picture don't help.
- The softness now comes from one summary for whole squares (`casters.wgsl`), read with a filter. It holds heights in the world, not depths: with a low sun, flat ground nearer the sun looks like a caster by depth.
- `a_thin_shadow_is_one_unbroken_line` measures it.
