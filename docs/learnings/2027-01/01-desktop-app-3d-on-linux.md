## 2027-01-01: On Linux, the desktop app gets 3D on Wayland but not on X11

- **Cause.** Electron 45 (Chromium 156) gives the page a WebGPU adapter by default on Wayland and none on X11. Measured with the packaged app on an Intel UHD 770: 3D on Wayland, 2D on X11 (#4844).
- **Don't just add a switch in `desktop/main.cjs`.** `--enable-features=Vulkan` gives X11 real 3D, but the app quits as it starts on a display that cannot present Vulkan. `--enable-unsafe-webgpu` hands computers without a graphics chip a software adapter, and 3D then crashes or draws at 2 frames a second. Issue #4876 has the table.
- **Testing it.** `xvfb-run` has no graphics support, so 3D never starts there whatever the computer has. Use a desktop that does, such as `weston --backend=headless --renderer=gl`, with `XDG_SESSION_TYPE=wayland`, then `LEGATUM_EXPECT_3D=1 npm run e2e` in `desktop/`.
