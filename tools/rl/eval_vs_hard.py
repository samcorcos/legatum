#!/usr/bin/env python3
"""Evaluate a LegatumPolicyValueNet checkpoint (1 neural seat vs 5 Hard AI seats).

Runs N 6-player Standard (48x32, turn_limit=300) games in parallel via `LegatumVecEnv`,
rotating the neural agent across seats 0..5 to eliminate seat-order bias, and reports
win rate, top-2 finish rate, mean VP rank, 95% Wilson CI, and average turns.
"""

from __future__ import annotations

import argparse
import json
import math
import sys
import time
from pathlib import Path
from typing import Any, Dict, Optional

_THIS_DIR = Path(__file__).resolve().parent
if str(_THIS_DIR) not in sys.path:
    sys.path.insert(0, str(_THIS_DIR))

import numpy as np  # noqa: E402
import torch  # noqa: E402
from legatum_env import (  # noqa: E402
    AGENT_MODE_MAP,
    OPPONENT_MODE_MAP,
    SEAT_MODE_HARD_FULL,
    SEAT_MODE_HARD_SCRIPTED,
    SEAT_MODE_NEURAL,
    LegatumVecEnv,
    unpack_flat_masks,
)
from model import (  # noqa: E402
    ACTION_DIM,
    LegatumPolicyValueNet,
    ModelConfig,
    select_masked_flat_actions,
)


def wilson_ci95(wins: int, n: int) -> tuple[float, float]:
    if n <= 0:
        return 0.0, 0.0
    z = 1.96
    p = wins / n
    denom = 1.0 + z * z / n
    center = (p + z * z / (2.0 * n)) / denom
    half = (z * math.sqrt((p * (1.0 - p) + z * z / (4.0 * n)) / n)) / denom
    return max(0.0, center - half), min(1.0, center + half)


@torch.no_grad()
def evaluate_model_vs_hard(
    model: Optional[LegatumPolicyValueNet],
    device: torch.device,
    games: int = 102,
    num_envs: int = 12,
    seed: int = 8100001,
    turn_limit: int = 300,
    opponent: str = "hard_full",
    agent_mode: str = "neural",
    deterministic: bool = True,
    temperature: float = 1.0,
    use_bf16: bool = True,
    lib_path: Optional[str] = None,
) -> Dict[str, Any]:
    """Evaluate `model` (1 seat) vs 5 Hard AI seats across `games` completed 6p games."""
    opp_mode = OPPONENT_MODE_MAP[opponent]
    ag_mode = AGENT_MODE_MAP[agent_mode]
    n_envs = max(1, min(num_envs, games))
    # Rotate neural seat across 0..5 across parallel envs
    neural_seats = np.array([i % 6 for i in range(n_envs)], dtype=np.int64)
    modes = np.full((n_envs, 6), opp_mode, dtype=np.uint8)
    for i, s in enumerate(neural_seats):
        modes[i, s] = ag_mode

    if model is not None:
        model.eval()

    wins = 0
    top2 = 0
    rank_sum = 0
    turns_sum = 0
    completed = 0
    rank_hist = [0] * 6

    t0 = time.perf_counter()
    amp_enabled = use_bf16 and device.type == "cuda"
    rng = np.random.default_rng(seed)

    with LegatumVecEnv(
        num_envs=n_envs,
        seed=seed,
        width=48,
        height=32,
        turn_limit=turn_limit,
        lib_path=lib_path,
    ) as env:
        env.set_seat_modes(modes)
        env.reset(seed=seed)

        act_buf = np.zeros((n_envs, 6, ACTION_DIM), dtype=np.int32)
        env_idx_arr = np.arange(n_envs)

        while completed < games:
            if model is not None:
                # Gather only the neural seat per env -> batch size = n_envs (6x less GPU work!)
                sp = env.spatial_np[env_idx_arr, neural_seats]
                gl = env.global_np[env_idx_arr, neural_seats]
                mk = env.masks_np[env_idx_arr, neural_seats]
                ct = env.city_tiles_np[env_idx_arr, neural_seats] if env.city_tiles_np is not None else None
                ut = env.unit_tiles_np[env_idx_arr, neural_seats] if env.unit_tiles_np is not None else None

                sp_t = torch.from_numpy(sp).to(device, non_blocking=True)
                gl_t = torch.from_numpy(gl).to(device, non_blocking=True)
                mk_t = torch.from_numpy(mk).to(device, non_blocking=True)
                ct_t = torch.from_numpy(ct).to(device, non_blocking=True) if ct is not None else None
                ut_t = torch.from_numpy(ut).to(device, non_blocking=True) if ut is not None else None
                m_res, m_eco, m_dip, m_tac = unpack_flat_masks(mk_t)

                with torch.amp.autocast(
                    device_type=device.type, dtype=torch.bfloat16, enabled=amp_enabled
                ):
                    out = model(sp_t, gl_t, city_tiles=ct_t, unit_tiles=ut_t)

                if deterministic:
                    flat = select_masked_flat_actions(out, m_res, m_eco, m_dip, m_tac)
                else:
                    flat = _sample_masked_flat_actions(
                        out, m_res, m_eco, m_dip, m_tac, temperature=temperature
                    )
                act_buf[env_idx_arr, neural_seats] = flat.cpu().numpy()
            else:
                # Uniform masked random baseline for neural seat
                mk = env.masks_np[env_idx_arr, neural_seats]
                m_res, m_eco, m_dip, m_tac = unpack_flat_masks(mk)
                for i in range(n_envs):
                    act_buf[i, neural_seats[i]] = _sample_random_np(
                        m_res[i], m_eco[i], m_dip[i], m_tac[i], rng
                    )

            env.step(act_buf)
            dones = env.done_np
            if dones.any():
                lw = env.last_winners_np
                lr = env.last_ranks_np
                lt = env.last_turns_np
                for i in np.flatnonzero(dones):
                    if completed >= games:
                        break
                    s = int(neural_seats[i])
                    w = int(lw[i, s])
                    r = int(lr[i, s])
                    wins += w
                    if r <= 2:
                        top2 += 1
                    rank_sum += r
                    if 1 <= r <= 6:
                        rank_hist[r - 1] += 1
                    turns_sum += int(lt[i])
                    completed += 1

    elapsed = time.perf_counter() - t0
    win_rate = wins / max(completed, 1)
    top2_rate = top2 / max(completed, 1)
    mean_rank = rank_sum / max(completed, 1)
    avg_turns = turns_sum / max(completed, 1)
    ci_lo, ci_hi = wilson_ci95(wins, completed)

    return {
        "games": completed,
        "opponent": opponent,
        "deterministic": deterministic,
        "wins": wins,
        "win_rate": round(win_rate, 4),
        "win_rate_ci95": [round(ci_lo, 4), round(ci_hi, 4)],
        "top2": top2,
        "top2_rate": round(top2_rate, 4),
        "mean_rank": round(mean_rank, 3),
        "rank_hist": rank_hist,
        "avg_turns": round(avg_turns, 1),
        "elapsed_sec": round(elapsed, 2),
        "games_per_min": round(completed / max(elapsed / 60.0, 1e-6), 2),
    }


def _sample_head(logits: torch.Tensor, mask: torch.Tensor, temperature: float, empty_val: int) -> torch.Tensor:
    masked = logits.float() / max(temperature, 1e-4)
    masked = masked.masked_fill(~mask, -1e9)
    probs = torch.softmax(masked, dim=-1)
    has_any = mask.any(dim=-1)
    flat_probs = probs.reshape(-1, probs.shape[-1])
    sampled = torch.multinomial(flat_probs, num_samples=1).squeeze(-1).reshape(probs.shape[:-1])
    return torch.where(has_any, sampled, torch.full_like(sampled, empty_val))


def _sample_masked_flat_actions(
    outputs: Dict[str, torch.Tensor],
    mask_research: torch.Tensor,
    mask_economy: torch.Tensor,
    mask_diplomacy: torch.Tensor,
    mask_tactics: torch.Tensor,
    temperature: float = 1.0,
) -> torch.Tensor:
    res = _sample_head(outputs["research"], mask_research, temperature, -1).unsqueeze(-1)
    eco = _sample_head(outputs["economy"], mask_economy, temperature, 0)
    dip = _sample_head(outputs["diplomacy"], mask_diplomacy, temperature, 0)
    tac = _sample_head(outputs["tactics"], mask_tactics, temperature, 0)
    return torch.cat([res, eco, dip, tac], dim=-1).to(dtype=torch.int32)


def _sample_random_np(m_res: np.ndarray, m_eco: np.ndarray, m_dip: np.ndarray, m_tac: np.ndarray, rng: np.random.Generator) -> np.ndarray:
    out = np.zeros(ACTION_DIM, dtype=np.int32)
    legal = np.flatnonzero(m_res)
    out[0] = int(rng.choice(legal)) if len(legal) > 0 else -1
    off = 1
    for head_m in (m_eco, m_dip, m_tac):
        for row in head_m:
            l = np.flatnonzero(row)
            out[off] = int(rng.choice(l)) if len(l) > 0 else 0
            off += 1
    return out


def main() -> int:
    p = argparse.ArgumentParser(description="Evaluate Legatum neural net vs 5 Hard AI seats.")
    p.add_argument("--checkpoint", type=str, default=None, help="Path to .pt checkpoint (omit for random baseline).")
    p.add_argument("--games", type=int, default=102, help="Number of 6-player games (multiple of 6 recommended).")
    p.add_argument("--num-envs", type=int, default=12, help="Parallel environments.")
    p.add_argument("--seed", type=int, default=8100001)
    p.add_argument("--turn-limit", type=int, default=300)
    p.add_argument(
        "--opponent",
        type=str,
        default="hard_full",
        choices=("hard_full", "hard_fast_full", "hard_scripted"),
    )
    p.add_argument(
        "--agent-mode",
        type=str,
        default="neural",
        choices=("neural", "hybrid_fast", "hybrid_full"),
    )
    p.add_argument("--stochastic", action="store_true", help="Sample from policy instead of argmax.")
    p.add_argument("--temperature", type=float, default=1.0)
    p.add_argument("--device", type=str, default="auto", choices=("auto", "cpu", "cuda"))
    p.add_argument("--out-json", type=str, default=None)
    args = p.parse_args()

    device = torch.device(
        args.device if args.device != "auto" else ("cuda" if torch.cuda.is_available() else "cpu")
    )
    model: Optional[LegatumPolicyValueNet] = None
    if args.checkpoint:
        ckpt = torch.load(args.checkpoint, map_location=device, weights_only=True)
        cfg = ModelConfig.from_dict(ckpt["model_config"])
        model = LegatumPolicyValueNet(cfg).to(device)
        model.load_state_dict(ckpt["model_state_dict"])
        model.eval()
        print(f"[eval] loaded {args.checkpoint} (params={model.count_parameters():,}) on {device}", flush=True)
    else:
        print(f"[eval] running masked random baseline on {device}", flush=True)

    res = evaluate_model_vs_hard(
        model=model,
        device=device,
        games=args.games,
        num_envs=args.num_envs,
        seed=args.seed,
        turn_limit=args.turn_limit,
        opponent=args.opponent,
        agent_mode=args.agent_mode,
        deterministic=not args.stochastic,
        temperature=args.temperature,
    )
    print(
        f"[eval] vs {res['opponent']} ({res['games']} games, {res['elapsed_sec']}s): "
        f"win={res['wins']}/{res['games']} ({res['win_rate']*100:.1f}%, 95% CI [{res['win_rate_ci95'][0]*100:.1f}%, {res['win_rate_ci95'][1]*100:.1f}%]) | "
        f"top2={res['top2_rate']*100:.1f}% | mean_rank={res['mean_rank']:.2f} | "
        f"ranks={res['rank_hist']} | avg_turns={res['avg_turns']}",
        flush=True,
    )
    if args.out_json:
        Path(args.out_json).write_text(json.dumps(res, indent=2), encoding="utf-8")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
