## 2026-12-31: Chrome refuses a shader that calls an entry point

- A WGSL function marked `@vertex`, `@fragment` or `@compute` cannot be called by another function. Chrome says "entry point functions cannot be the target of a function call" and the board falls back to the 2D map.
- naga, which checks our shaders in the Rust tests and draws them there, accepts such a call. So every drawing test passed while the 3D map did not open in Chrome (found while fixing #4464).
- What changed: put the shared body in a plain function that both entry points call. `crates/render/tests/shaders.rs::no_shader_calls_an_entry_point` now fails on such a call.
