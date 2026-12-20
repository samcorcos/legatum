# The Rust map renderer (wgpu): what tripped it up

Date: 2026-12-20 (issue 2298, `crates/render`)

- **Colours came out washed out** while vertex colours (the palette's sRGB bytes) went to an sRGB target unconverted:
  the GPU encoded them a second time. Superseded the same day (`20-native-units-banners.md`): targets and textures
  are now plain `Rgba8Unorm`/`Bgra8Unorm` and colours stay sRGB-encoded end to end, so blending matches a browser
  canvas. Never pick an `*Srgb` surface or texture format for the map.
- **Headless GPU on Linux:** `apt-get install mesa-vulkan-drivers` gives lavapipe (software Vulkan); wgpu finds it as
  `llvmpipe`, and a 48x32 save renders and reads back in well under a second. GitHub's hosted runners have no
  adapter unless that package is installed, so the render tests say so and pass unless `LEGATUM_REQUIRE_GPU` is set.
- **wgpu 31 API drift** from older examples: `request_adapter` returns `Result`; `VertexState.buffers` takes
  `Option<VertexBufferLayout>`; `TextureDescriptor` needs `texture_binding_view_dimension`; frames are presented
  with `queue.present(frame)`; `SurfaceConfiguration` has `color_space`; `get_mapped_range` returns `Result`;
  instances start from `InstanceDescriptor::new_without_display_handle()`.
- **A static library does not carry its frameworks:** Rust's `#[link(kind = "framework")]` on the iPhone side
  (Metal, QuartzCore, CoreGraphics, Foundation) must be linked by the app, so `LegatumEngine/Package.swift` lists them.
- **iOS compile checks on Linux work for the native crate:** `rustup target add aarch64-apple-ios` then
  `cargo check -p legatum-native --lib --target aarch64-apple-ios`. Building `legatum-wasm` alone for iOS fails (its
  `cdylib` needs Apple's linker); the release script builds only `legatum-native --lib`.
- **Building the mesh is cheap:** a 48x32 late-game view is about 8,000 triangles, built in about 0.1 ms, so the map
  is rebuilt whole on every view change and only the camera moves per frame.
