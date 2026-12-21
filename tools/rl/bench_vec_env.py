#!/usr/bin/env python3
"""End-to-end throughput benchmark: Rust Rayon VectorEnv -> Python zero-copy ctypes."""

from __future__ import annotations

import argparse
import math
import os
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from legatum_env import LegatumVecEnv  # noqa: E402


def run_benchmark(
    num_envs: int,
    steps: int,
    turn_limit: int,
    seed: int,
    mode: str,
) -> dict[str, float]:
    with LegatumVecEnv(
        num_envs=num_envs,
        seed=seed,
        width=48,
        height=32,
        turn_limit=turn_limit,
    ) as env:
        # Verify zero-copy pointer stability and initial finite observations.
        init_spatial_addr = env.spatial_addr
        init_global_addr = env.global_addr
        assert math.isfinite(env.spatial_mv[0])
        assert math.isfinite(env.global_mv[0])

        action_buf = None
        if mode == "python_actions":
            action_buf = env.make_action_buffer(fill=0)
            # Fill deterministic mixed action slots: research=0, city0=1, unit0=1.
            stride = env.action_dim
            for agent in range(env.num_envs * env.num_players):
                base = agent * stride
                action_buf[base] = 0  # research tech 0
                action_buf[base + 1] = 1  # city 0 melee/mounted
                action_buf[base + 1 + 16 + 7] = 1  # unit 0 step dir 0

        # Warmup 2 steps so Rayon thread pool is warm.
        for _ in range(2):
            env.step(action_buf)

        completed_games = 0
        t0 = time.perf_counter()
        for step_idx in range(steps):
            if action_buf is not None:
                # Vary unit move direction each step from Python side.
                move_dir = (step_idx % 6) + 1
                stride = env.action_dim
                u0_off = 1 + 16 + 7
                for agent in range(env.num_envs * env.num_players):
                    action_buf[agent * stride + u0_off] = move_dir
            env.step(action_buf)
            # Touch zero-copy Python views to ensure real end-to-end readback.
            dones = env.done_view()
            for i in range(env.num_envs):
                if dones[i]:
                    completed_games += 1
        elapsed = time.perf_counter() - t0

        assert env.spatial_addr == init_spatial_addr, "spatial buffer moved!"
        assert env.global_addr == init_global_addr, "global buffer moved!"
        # Spot-check finite observation after rollout.
        assert math.isfinite(env.global_mv[14])

        # Verify strict actions_len rejection.
        try:
            env.step([0, 0, 0])
            raise AssertionError("expected ValueError on short action buffer")
        except ValueError:
            pass

        saved_mv = env.spatial_view()

    # Verify memoryview is released on close() (prevents use-after-free).
    try:
        _ = saved_mv[0]
        raise AssertionError("expected ValueError on released memoryview after close()")
    except ValueError:
        pass

    env_turns = num_envs * steps
    env_turns_per_sec = env_turns / elapsed
    agent_turns_per_sec = env_turns_per_sec * 6
    games_per_sec_actual = completed_games / elapsed
    games_per_sec_est = env_turns_per_sec / float(turn_limit)

    return {
        "elapsed_s": elapsed,
        "env_turns": float(env_turns),
        "env_turns_per_sec": env_turns_per_sec,
        "agent_turns_per_sec": agent_turns_per_sec,
        "completed_games": float(completed_games),
        "games_per_sec_actual": games_per_sec_actual,
        "games_per_sec_est": games_per_sec_est,
    }


def main() -> None:
    parser = argparse.ArgumentParser(description="Benchmark LegatumVecEnv throughput")
    parser.add_argument("--num-envs", type=int, default=max(4, os.cpu_count() or 4))
    parser.add_argument("--steps", type=int, default=60)
    parser.add_argument("--turn-limit", type=int, default=60)
    parser.add_argument("--seed", type=int, default=42)
    args = parser.parse_args()

    print(
        f"Legatum VectorEnv Benchmark | CPUs={os.cpu_count()} | "
        f"num_envs={args.num_envs} (6-player 48x32) | steps={args.steps} | turn_limit={args.turn_limit}"
    )
    for mode in ("python_actions", "rust_masked_random"):
        res = run_benchmark(
            num_envs=args.num_envs,
            steps=args.steps,
            turn_limit=args.turn_limit,
            seed=args.seed,
            mode=mode,
        )
        print(
            f"  [{mode:18s}] "
            f"elapsed={res['elapsed_s']:.3f}s | "
            f"env-turns/s={res['env_turns_per_sec']:.1f} | "
            f"agent-turns/s={res['agent_turns_per_sec']:.1f} | "
            f"completed_games={int(res['completed_games'])} "
            f"({res['games_per_sec_actual']:.2f} actual games/s, "
            f"{res['games_per_sec_est']:.2f} @ {args.turn_limit}t games/s)"
        )


if __name__ == "__main__":
    main()
