# The Rust rules engine runs on an NVIDIA GPU, correctly but slower than a CPU

Date: 2026-12-22
Issue: #2553 (step 3).

- **Question:** can a GPU play the unit phase (`resolve_tactical_turn`: orders, ranged fire, movement, combat, healing) with the engine's own Rust code, identically to the CPU and clearly faster than all threads of a good machine?
- **Identical: yes.** On an L4, 5,120 positions at once gave the CPU's results. Separate games were compared in full (state and every event), dice variations by a digest of units, cities and event count. The test used 64 positions from four six-player Hard games, turns 40 to 200.
- **Faster: no.**

| Unit phases per second | Separate games | 32 dice variations of one position per group |
| --- | ---: | ---: |
| L4 GPU, strongest optimisation that assembled | 2,880 | 5,600 |
| The 12 CPU threads beside that L4 | about 3,000 to 3,200 | not measured |
| M3 Max, 16 threads | 10,809 | not measured |

- **Why:** a GPU runs threads in groups of 32 that move in step. Different games take different branches, so a full group of 32 took 2.6 seconds, against roughly 3.5 for playing its games one after another. Even 32 identical copies reached only 5,500 a second, so branching is not the only limit; the rest is probably memory (the engine follows pointers all over it), but that was not profiled.
- **A hand-written kernel is not 100x either.** Movement-cost fields, the friendliest part, written for the GPU by hand: 2.41 million a second on the L4, 0.86 million on 16 M3 Max threads (2.8x) and 0.29 million on the L4 machine's 12 threads (8.2x).
- **Not measured:** an A100, H100 or G4. Colab had none free.
- **Decision (maintainer, 2026-12-22):** no more GPU work on the engine; simulation speed comes from the CPU engine.

How it was built, if anyone tries again (nothing of this is in the repository):

- `std` has no NVIDIA target. A custom target made from `nvptx64-nvidia-cuda` with `"os": "zkvm"` and `"singlethread": true` builds it, with nightly `-Z build-std=std,panic_abort`, a one-line patch for `MIN_ALIGN`, and stubs for the zkVM `sys_*` hooks.
- Nightly's `llvm-bitcode-linker` passes `Os`, which LLVM has dropped: wrap the linker and pass `-O0` or `-O2`.
- `-Cpanic=immediate-abort` and no JSON on the GPU cut the code from 98 MB to 30 MB. Build positions on the CPU in `cuMemAllocManaged` memory, where both sides use the same addresses. `SightMemo` must be replaced on the GPU, because hash tables are laid out differently there.
- `ptxas` ran out of memory or ran over 14 minutes on the whole program. Split into about 70 modules (`ptxas -c`, then `nvlink`) it took 19 seconds.
- `ptxas -O1` miscompiled one recursive function, `BTreeMap::clone_subtree` for `Hex` sets, whenever threads in one group diverged. Compile that function with `-O0`. One thread per group hides the bug, so always test full groups too.
- A phase needs under 3 MB per thread with a bump allocator that never frees.
