# 2026-12-30: Rust 1.98.1 gets sums of negated values wrong on Apple M-series Macs

Refs #4199, #4168, #4170. Toolchain bump: #4257.

**What goes wrong.** `items.map(|x| -x).sum()` can return a wrong total for four or more items, with no error. LLVM's loop unroller splits the sum into partial sums, then combines them with the loop's own operation. Here that is a subtraction, so the partial sums cancel instead of adding up. The upstream report is [rust-lang/rust#162398](https://github.com/rust-lang/rust/issues/162398) and the fix is [llvm/llvm-project#210957](https://github.com/llvm/llvm-project/pull/210957). **Rust 1.99.0 is the first release with the fix.** Our pinned 1.98.1 does not have it.

**Which builds.** In 1.98.1's LLVM source, AArch64 turns this splitting on only for Apple M-series tuning, the default for `aarch64-apple-darwin`. The loop must also be a single block with no calls. Generic arm64, Neoverse N2, x86 and WASM never use it. So the browser game, the desktop app, CI and the hosted benchmarks cannot hit this bug.

**Which sums.** Two in `crates/ai/src/deals.rs`: the resources already requested in `resource_buy_gold`, and the pending Food in `food_need`. A wrong total made the AI ask again for Food or resources it had already requested. Both now sum `.abs()`, as `caravans.rs` has since #4170. Correctly compiled builds give the same totals as before.

**Checked and left alone.** `ally_front` in `crates/ai/src/plan.rs` calls a function with its own loops for each item, and the "Exported to" sum in `crates/client/src/supply.rs` compares text for each item. Neither shows the fault in the compiled crates.

**What was tested**

| Check | Build | Result |
| --- | --- | --- |
| Reduced test of ten sum shapes, run under QEMU | Linux arm64 tuned for Apple M1, Neoverse N2 and generic, opt-level 1, 2, 3 and s, on 1.98.1 and 1.101.0 | Wrong only on 1.98.1 with M1 tuning at opt-level 1. 1.99.0 is right too (M1, opt-level 1 and 3) |
| AI deal tests, run under QEMU | The real crate, Linux arm64 tuned for M1, `ci-test` profile (opt-level 1) | Both new tests fail with the old sums and pass with the new ones |
| Search of the compiled core, AI and client crates for the wrong instruction | `aarch64-apple-darwin`, opt-level 1 | Only the two sums above |
| The same search | Neoverse N2, opt-level 3 | None |
| The same search, before the fix | `aarch64-apple-darwin`, opt-level 3 | None |
| The same search on the whole simulator, before the fix | Linux arm64 tuned for M1, `release` and `sim` profiles | None |

**Are past results in doubt?** We found no evidence of it. Hosted benchmarks run on Neoverse N2, and the Mac simulation commands we checked use the `release` profile. The search covers our own crates as they are now, so it does not prove anything about older code or a `ci-test` build on a Mac. Nothing here ran on a real Mac.

**How to check a sum again.** Build with `RUSTFLAGS="--emit=llvm-ir,link"` for the Apple target and search the `.ll` files for `%bin.rdx` followed by `= sub`. The unroller names its combining step `bin.rdx`, and in a correct integer sum that step is an `add`. This shows what the compiler really did to each loop, which reading the source cannot.

**Until the bump.** In native code, sum magnitudes (`.map(|x| x.abs()).sum()`) rather than negated values, and give the test four or more items.
