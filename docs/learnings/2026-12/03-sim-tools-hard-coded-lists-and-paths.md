## 2026-12-03: Sim tools that drifted from the code they drive

Two tool bugs failed silently, each because a tool held its own copy of something the code already knows:

- **A tool that builds with cargo must run the binary from `${CARGO_TARGET_DIR:-target}`.** Each worktree has its own target dir (`docs/ops/multi-agent.md`), so a hard-coded `target/release/...` runs a stale binary or none. In Python, `ROOT / (os.environ.get("CARGO_TARGET_DIR") or "target")` (a relative value is relative to where cargo ran, the repo root for these scripts). `card_loop_nightly.py` and `decision-audit/run.sh` were fixed; `tools/gates/scenario.py` still has the bug. A build of another commit in a temporary worktree must not inherit the caller's `CARGO_TARGET_DIR`: cargo keys workspace crates by name and version, so it would reuse the caller's crates and run the wrong engine.
- **Repo scripts anchor paths to the repo root** (`Path(__file__).resolve().parents[2]`), not the working directory. `refresh-save-version-fixtures.py` run from elsewhere found no fixtures and reported "refreshed 0" with exit 0.

Not a bug: **the weekly ablation's nine factions are right.** The simulator's default roster seats nine factions; Egypt and Rome play only in the opt-in eleven-faction census (`--all-factions`), so ablating their rules needs that roster, not just two more loop entries.
