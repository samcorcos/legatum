# C ABI + `ctypes` bridge for the offline RL spike (`crates/rl`)

Date: 2026-12-20 (issue #2309, PR #2314)

**Decision.**
Use a thin `extern "C"` ABI exported from a workspace `cdylib` (`crates/rl`, `liblegatum_rl.so`) paired with a Python `ctypes` wrapper (`tools/rl/legatum_env.py`) for the Spike 2 vectorized RL environment, rather than adding PyO3 / maturin to the Cargo workspace.

**Why.**
1. **Zero new third-party dependencies:** `crates/rl` depends only on `legatum-core` and workspace `rayon`, avoiding Python-version-coupled PyO3 build toolchains in CI and offline VMs.
2. **Stdlib-only Python compatibility:** `tools/rl/legatum_env.py` works out of the box with plain Python 3.12 (`ctypes` + `memoryview`) and exposes owned NumPy / PyTorch tensor snapshots when those libraries are installed.
3. **FFI & memory safety:** every `extern "C"` entry point wraps its body in `std::panic::catch_unwind`, caps `num_envs` to `1..=4096`, validates `actions_len` strictly (returning `-1` on mismatch), and releases all Python `memoryview`s before `legatum_vec_free` to prevent use-after-free.

**Scope.**
Offline research spike only. Nothing in `crates/rl` or `tools/rl/` ships in the browser, desktop, or iPhone builds, and no game rule or shipped AI default changes. If learned-AI training graduates past spikes, we can revisit PyO3 if richer Python object interop is needed.
