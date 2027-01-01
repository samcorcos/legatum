# Graphics performance ratchet (Loop 6 sub-procedure)

Part of **Loop 6 — Performance** ([perf-supervisor.md](perf-supervisor.md)). Reusable multi-model, hardware-measured procedure for improving Legatum's 3D WebGPU and 2D map rendering performance without visual or gameplay quality loss (established in #3929; tracked in #3820). Any agent family (`gemini`, `claude`, or `chatgpt`) can run or resume it using the stub below.

**Coordination rule:** Claim an exclusive **idle-GPU timing window** on the measurement host before running Phase 0 or before/after timings; do not run concurrent Loop 5 3D renders or Loop 7 headless Chromium screenshot suites on that host during measurements.

## Stub (the whole thread or scheduled prompt)

```text
Run Legatum Loop 6 (Graphics performance ratchet) for samcorcos/legatum as <gemini|claude|chatgpt>. Fetch origin, then read docs/ops/loops/graphics-perf-ratchet.md from origin/master and follow its "Prompt" section exactly. Read the file fresh on every run; never work from a remembered or pasted copy.
```

## Prompt

```text
Use six players in total with every AI on Normal when starting or replaying a game.
Run Loop 6's Graphics Performance Ratchet on samcorcos/legatum until the target frame-time budgets in `docs/ops/loops/perf-supervisor.md` are met (`p95 <= 17 ms`, `p99 <= 20 ms` on dense 3D late-game boards at `2880x1800` warmed 60 s), progress stops and five new directions fail too (Phase 5), or the maintainer tells you to pause or stop. Your stub names your agent family (gemini, claude, or chatgpt); follow AGENTS.md, CLAUDE.md, docs/ops/multi-agent.md, and docs/ops/loops/README.md.

1. Scope, tracking, and multi-model consensus RFC (before changing shaders or architecture)
- Check open issues under the `Performance` milestone (starting with #3820) and open `status:handoff` graphics-perf PRs before starting a new cycle. Resume unowned handoffs first.
- Pin a single current `origin/master` 40-char commit SHA as the baseline for the cycle. If recent renderer PRs have materially changed hot passes since the last baseline, re-pin to current `origin/master` first.
- For any new optimization campaign (or before entering structural shader/architecture changes), post an RFC on the tracking issue and immediately dispatch two independent model families via T3 `delegate_task` (`role: "review"`) to perform independent codebase audits first (verifying exact files, lines, invariants, and visual risks against the pinned SHA without leading conclusions), then iterate until all participating families record explicit consensus on the phased plan, invariants, and parity bar.
- Use an isolated git worktree and private `CARGO_TARGET_DIR` per active branch so builds and edits never collide.

2. Phase 0 — Hardware profiling first (never rank work from code inspection alone)
- Claim an exclusive idle-GPU window on the measurement host before profiling (no concurrent Loop 5 renders or Loop 7 screenshot suites).
- Measure end-to-end cost × invocation frequency (`ms/s`) per target hardware class (integrated GPU and Apple Silicon / discrete GPU) across distinct workloads:
  - **Idle / ambient:** water, flags, fish, wind, and animated props in view vs. dry scenes, hidden tabs, and animations off / reduced motion.
  - **Hover & UI overlays:** pointer motion across hexes and order-confirm ripples (confirming 0 3D submissions when the 3D marks page and board inputs are unchanged, while preserving exceptions such as a selected Settler's founding ring).
  - **Active camera & turn transitions:** steady pan, zoom, rotate, roam, and turn-end / fog-reveal bursts on both early-game and dense late-game scenes.
- Keep diagnostic screening (`1000×600` and `1440×900`, DPR 1 and 2, native and headless Chromium WebGPU) separate from the `#2820` acceptance bar (visible browser at `2880×1800`, at least 3 warmed unrecorded 60 s trials, `p95 <= 17 ms`, `p99 <= 20 ms`). Set concrete numeric targets for integrated GPUs after Phase 0 rather than promising an unmeasured multiplier.
- Instrument GPU pass times with adapter-gated WebGPU `timestamp-query` (zero overhead in normal builds) on real pass boundaries: ground page paint (`paint_page`, noting page-paint count since cached pages do not run on warm frames), `sun_depth`, `casters_gather`, `casters_spread`, `sun_depth + casters_gather` combined, the **intact** `board` pass (never split a multisampled render pass just to time it, as splitting alters MSAA load/store traffic), `contact`, `calm`, `laid`, and `halver`. Record whether Chrome's default 100 µs timestamp quantization is disabled.
- Attribute costs *inside* the intact `board` pass using controlled one-cost-off diagnostic ablations (never shipped enabled by default), and count how often sun inputs are unchanged between frames before considering shadow reuse.
- Run all hardware timings and drawing tests on real hardware GPUs (never force SwiftShader, Mesa `llvmpipe`, or substitute software drivers) and verify every drawing test actually drew and did not skip.
- Post the pinned SHA, hardware details, pass-timing table, `ms/s` ranking, and numeric targets on the tracking issue before implementing optimizations.

3. Evidence-ranked iteration (one small, isolated, reversible PR per win)
- Rank candidates by measured **`ms/s` saved per target machine**, treating risk classes as guardrails rather than a fixed queue:
  - **Class A — Exact / zero-visual-change wins (lowest risk):** skipping redundant 3D submissions (such as overlay-only hover/order-confirm repaints), reducing idle/ambient GPU time per second without altering look, CPU/JS/WASM/invalidation cleanups, mathematically exact shader early-outs (checked on every wonder and coast edge case), and verified per-mesh-family backface culling.
  - **Class B — Hot-pass specialization & lookup optimization:** warm-frame ground/water shader specialization and tighter shadow fast paths (preserving identical soft edges), pursued only when Phase 0 intact-pass ablations confirm those paths dominate on target hardware.
  - **Class C — Structural / architectural changes (highest risk):** shadow-map reuse or tiling, depth prepass, GPU marks/compute heights, compressed textures, or deeper pipeline rewrites. Defer Class C unless post-merge measurements after Classes A–B still point to that pass as the primary bottleneck.
- Keep each PR small, reversible, and self-contained: one optimization hypothesis per PR, with **interleaved** before/after measurements on the exact same pinned scene and idle GPU exceeding ~5% noise. Do not bundle unrelated shader, CPU, and UI changes into one PR.

4. Zero-quality-loss ship gates (required for every optimization PR)
- **Operational exactness:** define exact parity as zero reproducible pixel difference beyond the same device's own repeat-run noise (established from repeated unchanged controls in the same session, accounting for known per-driver LSB variance). Any change exceeding repeat-run noise is a visual change and requires explicit `legatum-art-reviewer` approval and no regression on Loop 5's readability quiz.
- **Functional & privacy parity:** verify animations/motion, hover/selection picking accuracy, 2D map fallback, and fog-of-war privacy (nothing drawn may depend on unseen tiles or unmet civilizations).
- **Hardware checks:**
  - Any PR touching `crates/render/src/board/` or `.wgsl` files must pass native `crates/render --features landscape` hardware drawing tests (verified to have drawn and passed, not skipped) plus a trial merge check with current `origin/master` (`cargo clippy -p legatum-render --features landscape --all-targets -- -D warnings` and at least one real hardware drawing test).
  - Any PR touching UI or map-canvas rendering (`app/src/map/`) must pass live browser visual verification at `1000×600` and `1440×900` (and relevant zooms) before marking Ready.
- **Standard repository gates:**
  - `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, relevant `cargo test` (`--release` for heavy suites), relevant `app` `vitest` + `tsc -b` + `npm run typecheck:strict-ui` + `npm run build`.
  - `python3 tools/gates/check.py --checks-only --skip art --base origin/master HEAD` (and list required specialist reviewers).
  - Get the commit through [review before the pull request](../multi-agent.md#review-before-the-pull-request) by a different model family (never self-review or self-merge), then open the PR from it, post required upfront specialist verdicts as triggered by `check.py` at the exact 40-char head SHA, label it `needs-review` + `author:<family>` + appropriate `lane:*` and release active `claimed:<family>` on the issue.

5. Follow through to `MERGED`, re-measure, pause at finish line, and clean up
- Address review findings promptly, re-verify on the updated head, and re-dispatch independent review until the PR is `MERGED` on `master`.
- After each merge, remove scratch scenes, temporary captures, `target*` build output, and merged extra worktrees (plain `git worktree remove`, never forced).
- Re-measure `origin/master` after each landed optimization (or small batch of exact wins) to update the remaining `ms/s` bottleneck ranking before choosing the next PR.
- **When progress stops:** after 5 consecutive non-winning candidates or 7 days without a confirmed gain, [try five new directions](README.md#shared-measurement-and-anti-waste-rules) (shared rule 5 in `docs/ops/loops/README.md`).
- **Finish line and pause:** once all target budgets in `docs/ops/loops/perf-supervisor.md` pass, or those five directions fail too, post a concise before/after summary table on the tracking issue, record durable lessons in `docs/learnings/YYYY-MM/<DD>-<slug>.md`, update `docs/status/perf-surface.md`, release any active claim, and pause active optimization so only the nightly regression alarm runs.
```

## Health and stopping

- **Healthy:** While an active cycle is running, Phase 0 hardware measurements are pinned to a current `origin/master` commit on an idle GPU, each optimization lands as a small parity-verified PR with interleaved before/after numbers and independent peer review, and merged worktrees/build outputs are cleaned up as the loop advances.
- **Stop:** Pause automatically once all budgets pass or the five new directions tried after a plateau have failed too, or immediately when the maintainer tells the thread or scheduler to pause or stop.
