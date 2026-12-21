#!/usr/bin/env python3
"""Stage B: Multi-head masked PPO self-play + Hard AI league trainer for Legatum (#2309).

Trains `LegatumPolicyValueNet` directly on `LegatumVecEnv` (`liblegatum_rl.so`) using:
- Exact per-turn Rust legality masks across all 4 heads (Research, City Economy, Diplomacy, Unit Tactics)
- Warm-start from a Behavior Cloning `.pt` checkpoint + optional KL-to-BC anchor penalty
- Configurable opponent mix per environment (pure 6-seat self-play or N neural + (6-N) Hard AI seats)
- Periodic evaluation against Hard AI + automatic best checkpoint and INT8 `.lqw` export
"""

from __future__ import annotations

import argparse
import copy
import json
import sys
import time
from pathlib import Path
from typing import Any, Dict, List, Optional, Tuple

_THIS_DIR = Path(__file__).resolve().parent
if str(_THIS_DIR) not in sys.path:
    sys.path.insert(0, str(_THIS_DIR))

import numpy as np  # noqa: E402
import torch  # noqa: E402
import torch.nn.functional as F  # noqa: E402
from eval_vs_hard import evaluate_model_vs_hard  # noqa: E402
from legatum_env import (  # noqa: E402
    AGENT_MODE_MAP,
    MASK_LEN,
    OPPONENT_MODE_MAP,
    SEAT_MODE_HARD_SCRIPTED,
    SEAT_MODE_NEURAL,
    LegatumVecEnv,
    unpack_flat_masks,
)
from model import (  # noqa: E402
    ACTION_DIM,
    GLOBAL_DIM,
    MAP_HEIGHT,
    MAP_WIDTH,
    MAX_CITIES,
    MAX_UNITS,
    SCHEMA_VERSION,
    SPATIAL_C,
    LegatumPolicyValueNet,
    ModelConfig,
    export_quantized_weights,
)


def _head_sample_and_logprob(
    logits: torch.Tensor,
    mask: torch.Tensor,
    empty_val: int,
    actions: Optional[torch.Tensor] = None,
) -> Tuple[torch.Tensor, torch.Tensor, torch.Tensor]:
    """Sample (or evaluate) masked categorical actions; return (action, sum_logprob, sum_entropy).

    Slots with fewer than 2 legal actions contribute 0 to log_prob and entropy (forced/empty choice).
    """
    logits_f = logits.float().masked_fill(~mask, -1e9)
    log_probs = F.log_softmax(logits_f, dim=-1)
    probs = log_probs.exp()

    legal_counts = mask.sum(dim=-1)
    has_any = legal_counts > 0
    has_choice = legal_counts > 1  # only non-trivial choices carry policy gradient

    if actions is None:
        flat_p = probs.reshape(-1, probs.shape[-1])
        # Guard all-false rows before multinomial
        safe_p = torch.where(
            has_any.reshape(-1, 1),
            flat_p,
            torch.full_like(flat_p, 1.0 / flat_p.shape[-1]),
        )
        sampled = torch.multinomial(safe_p, num_samples=1).squeeze(-1).reshape(logits.shape[:-1])
        act = torch.where(has_any, sampled, torch.full_like(sampled, empty_val))
    else:
        act = actions

    safe_idx = act.clamp(min=0).unsqueeze(-1)
    chosen_lp = log_probs.gather(-1, safe_idx).squeeze(-1)
    chosen_lp = torch.where(has_choice, chosen_lp, torch.zeros_like(chosen_lp))

    ent = -(probs * log_probs.clamp(min=-20.0)).masked_fill(~mask, 0.0).sum(dim=-1)
    ent = torch.where(has_choice, ent, torch.zeros_like(ent))

    if chosen_lp.ndim > 1:
        return act, chosen_lp.sum(dim=-1), ent.sum(dim=-1), has_choice.float().sum(dim=-1)
    return act, chosen_lp, ent, has_choice.float()


def _head_kl(
    logits: torch.Tensor,
    ref_logits: torch.Tensor,
    mask: torch.Tensor,
) -> torch.Tensor:
    """Per-sample summed KL(pi || pi_ref) over slots with >= 2 legal actions."""
    has_choice = mask.sum(dim=-1) > 1
    lp = F.log_softmax(logits.float().masked_fill(~mask, -1e9), dim=-1)
    ref_lp = F.log_softmax(ref_logits.float().masked_fill(~mask, -1e9), dim=-1)
    p = lp.exp()
    kl = (p * (lp - ref_lp).clamp(-20.0, 20.0)).masked_fill(~mask, 0.0).sum(dim=-1)
    kl = torch.where(has_choice, kl, torch.zeros_like(kl))
    return kl.sum(dim=-1) if kl.ndim > 1 else kl


def evaluate_policy_heads(
    outputs: Dict[str, torch.Tensor],
    masks_flat: torch.Tensor,
    actions_flat: Optional[torch.Tensor] = None,
    ref_outputs: Optional[Dict[str, torch.Tensor]] = None,
    kl_entity_heads: bool = True,
) -> Tuple[torch.Tensor, torch.Tensor, torch.Tensor, torch.Tensor, torch.Tensor]:
    """Sample or evaluate all 4 masked policy heads.

    Returns `(actions_flat [B, 56], total_logprob [B], total_entropy [B], total_kl [B], active_slots [B])`.
    """
    m_res, m_eco, m_dip, m_tac = unpack_flat_masks(masks_flat)

    if actions_flat is not None:
        a_res = actions_flat[:, 0].long()
        a_eco = actions_flat[:, 1:17].long()
        a_dip = actions_flat[:, 17:24].long()
        a_tac = actions_flat[:, 24:56].long()
    else:
        a_res = a_eco = a_dip = a_tac = None

    act_res, lp_res, ent_res, n_res = _head_sample_and_logprob(outputs["research"], m_res, -1, a_res)
    act_eco, lp_eco, ent_eco, n_eco = _head_sample_and_logprob(outputs["economy"], m_eco, 0, a_eco)
    act_dip, lp_dip, ent_dip, n_dip = _head_sample_and_logprob(outputs["diplomacy"], m_dip, 0, a_dip)
    act_tac, lp_tac, ent_tac, n_tac = _head_sample_and_logprob(outputs["tactics"], m_tac, 0, a_tac)

    if actions_flat is None:
        flat_out = torch.cat([act_res.unsqueeze(-1), act_eco, act_dip, act_tac], dim=-1).to(
            dtype=torch.int32
        )
    else:
        flat_out = actions_flat

    total_lp = lp_res + lp_eco + lp_dip + lp_tac
    total_ent = ent_res + ent_eco + ent_dip + ent_tac
    active_slots = (n_res + n_eco + n_dip + n_tac).clamp(min=1.0)

    if ref_outputs is not None:
        total_kl = _head_kl(outputs["research"], ref_outputs["research"], m_res) + _head_kl(
            outputs["diplomacy"], ref_outputs["diplomacy"], m_dip
        )
        if kl_entity_heads:
            total_kl = (
                total_kl
                + _head_kl(outputs["economy"], ref_outputs["economy"], m_eco)
                + _head_kl(outputs["tactics"], ref_outputs["tactics"], m_tac)
            )
    else:
        total_kl = torch.zeros_like(total_lp)

    return flat_out, total_lp, total_ent, total_kl, active_slots


def _freeze_batchnorm_eval(module: torch.nn.Module) -> None:
    """Keep BatchNorm2d layers in eval mode during PPO updates so rollout/update stats match."""
    for m in module.modules():
        if isinstance(m, torch.nn.BatchNorm2d):
            m.eval()


def train_ppo(args: argparse.Namespace) -> Dict[str, Any]:
    torch.manual_seed(args.seed)
    np.random.seed(args.seed)
    if torch.cuda.is_available():
        torch.cuda.manual_seed_all(args.seed)

    device = torch.device(
        args.device if args.device != "auto" else ("cuda" if torch.cuda.is_available() else "cpu")
    )
    use_bf16 = device.type == "cuda" and args.amp != "off"

    kl_entity_heads = True
    if args.init_checkpoint:
        ckpt = torch.load(args.init_checkpoint, map_location=device, weights_only=True)
        cfg_dict = dict(ckpt["model_config"])
        if args.entity_aligned:
            cfg_dict["entity_aligned"] = True
        config = ModelConfig.from_dict(cfg_dict)
        model = LegatumPolicyValueNet(config).to(device)
        src_sd = ckpt["model_state_dict"]
        if args.entity_aligned and not ckpt["model_config"].get("entity_aligned", False):
            # Transfer all matching trunk + global + fusion + research + diplomacy + value weights.
            # Do not KL-anchor the freshly initialized city/unit entity heads to random weights.
            kl_entity_heads = False
            dst_sd = model.state_dict()
            loaded_keys = [
                k for k, v in src_sd.items() if k in dst_sd and dst_sd[k].shape == v.shape
            ]
            for k in loaded_keys:
                dst_sd[k] = src_sd[k]
            model.load_state_dict(dst_sd)
            print(
                f"[ppo] warm-started entity-aligned model from BC {args.init_checkpoint} "
                f"(transferred {len(loaded_keys)}/{len(dst_sd)} tensors, params={model.count_parameters():,})",
                flush=True,
            )
        else:
            model.load_state_dict(src_sd)
            print(
                f"[ppo] warm-started from {args.init_checkpoint} "
                f"(epoch={ckpt.get('epoch')}, params={model.count_parameters():,})",
                flush=True,
            )
    else:
        config = ModelConfig(entity_aligned=args.entity_aligned)
        model = LegatumPolicyValueNet(config).to(device)
        if args.init_keep_bias != 0.0:
            with torch.no_grad():
                b = float(args.init_keep_bias)
                # Zero-scale residual policy head weights (ControlNet / residual-RL init)
                # so Step-0 logits are strictly [b, 0, 0, ...] and deterministic eval@000
                # matches the backing Hard AI 100% bit-for-bit.
                model.diplomacy_head.weight.mul_(0.01)
                model.diplomacy_head.bias.zero_()
                model.diplomacy_head.bias[0::config.diplo_actions] = b + 1.5
                if config.entity_aligned:
                    model.city_entity_head[-1].weight.mul_(0.01)
                    model.city_entity_head[-1].bias.zero_()
                    model.city_entity_head[-1].bias[0] = b
                    model.unit_entity_head[-1].weight.mul_(0.01)
                    model.unit_entity_head[-1].bias.zero_()
                    model.unit_entity_head[-1].bias[0] = b
                else:
                    model.economy_head.weight.mul_(0.01)
                    model.economy_head.bias.zero_()
                    model.economy_head.bias[0::config.city_actions] = b
                    model.tactics_head.weight.mul_(0.01)
                    model.tactics_head.bias.zero_()
                    model.tactics_head.bias[0::config.unit_actions] = b
        print(
            f"[ppo] initialized fresh model (entity_aligned={config.entity_aligned}, "
            f"keep_bias={args.init_keep_bias}, params={model.count_parameters():,})",
            flush=True,
        )

    ref_model: Optional[LegatumPolicyValueNet] = None
    if args.bc_kl_coef > 0.0:
        ref_model = copy.deepcopy(model).eval()
        for p in ref_model.parameters():
            p.requires_grad_(False)

    optimizer = torch.optim.AdamW(model.parameters(), lr=args.lr, weight_decay=args.weight_decay)

    out_dir = Path(args.out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)

    # Configure per-env seat modes: `hard_seats` Hard AI opponents + (6 - hard_seats) neural seats.
    n_envs = args.num_envs
    hard_seats = max(0, min(5, args.hard_seats))
    n_neural_per_env = 6 - hard_seats
    agent_seat_mode = AGENT_MODE_MAP[args.agent_mode]
    opp_seat_mode = OPPONENT_MODE_MAP[args.opponent]
    modes = np.full((n_envs, 6), agent_seat_mode, dtype=np.uint8)
    neural_mask_np = np.ones((n_envs, 6), dtype=bool)
    if hard_seats > 0:
        for e in range(n_envs):
            # Rotate which seats are neural so seat order is balanced across envs
            for k in range(hard_seats):
                s = (e + n_neural_per_env + k) % 6
                modes[e, s] = opp_seat_mode
                neural_mask_np[e, s] = False

    # Precompute flat (env_idx, seat_idx) indices for neural seats
    neural_e, neural_s = np.nonzero(neural_mask_np)
    n_slots = len(neural_e)  # n_envs * n_neural_per_env
    T = args.rollout_steps

    print(
        f"[ppo] device={device} bf16={use_bf16} envs={n_envs} hard_seats={hard_seats}/6 "
        f"neural_slots={n_slots} T={T} batch={n_slots*T} updates={args.updates} "
        f"lr={args.lr} bc_kl={args.bc_kl_coef}",
        flush=True,
    )

    # Host rollout buffers (spatial stored as fp16 in RAM to stay compact)
    buf_spatial = np.empty((T, n_slots, MAP_HEIGHT, MAP_WIDTH, SPATIAL_C), dtype=np.float16)
    buf_global = np.empty((T, n_slots, GLOBAL_DIM), dtype=np.float32)
    buf_masks = np.empty((T, n_slots, MASK_LEN), dtype=np.uint8)
    buf_city_tiles = np.full((T, n_slots, MAX_CITIES), -1, dtype=np.int16)
    buf_unit_tiles = np.full((T, n_slots, MAX_UNITS), -1, dtype=np.int16)
    buf_actions = np.empty((T, n_slots, ACTION_DIM), dtype=np.int32)
    buf_logprobs = np.empty((T, n_slots), dtype=np.float32)
    buf_values = np.empty((T, n_slots), dtype=np.float32)
    buf_rewards = np.empty((T, n_slots), dtype=np.float32)
    buf_dones = np.empty((T, n_slots), dtype=np.float32)
    buf_alive = np.empty((T, n_slots), dtype=np.float32)

    history: List[Dict[str, Any]] = []
    best_eval_score = -1e9
    t_start = time.perf_counter()

    with LegatumVecEnv(
        num_envs=n_envs,
        seed=args.seed,
        width=MAP_WIDTH,
        height=MAP_HEIGHT,
        turn_limit=args.turn_limit,
    ) as env:
        env.set_seat_modes(modes)
        env.reset(seed=args.seed)

        act_full = np.zeros((n_envs, 6, ACTION_DIM), dtype=np.int32)

        if args.eval_every > 0 and args.eval_games > 0:
            ev0 = evaluate_model_vs_hard(
                model=model,
                device=device,
                games=args.eval_games,
                num_envs=min(12, args.eval_games),
                seed=args.eval_seed,
                turn_limit=args.turn_limit,
                opponent=args.eval_opponent,
                agent_mode=args.eval_agent_mode or args.agent_mode,
                deterministic=True,
            )
            best_eval_score = ev0["win_rate"] * 10.0 - ev0["mean_rank"]
            print(
                f"  [eval@000] vs {ev0['opponent']}: "
                f"win={ev0['wins']}/{ev0['games']} ({ev0['win_rate']*100:.1f}%) "
                f"top2={ev0['top2_rate']*100:.1f}% rank={ev0['mean_rank']:.2f}",
                flush=True,
            )

        for update in range(1, args.updates + 1):
            u_t0 = time.perf_counter()
            model.eval()

            ep_wins = 0
            ep_top2 = 0
            ep_count = 0
            ep_rank_sum = 0

            # 1. Rollout collection
            with torch.no_grad():
                for t in range(T):
                    sp = env.spatial_np[neural_e, neural_s]
                    gl = env.global_np[neural_e, neural_s]
                    mk = env.masks_np[neural_e, neural_s]
                    ct = env.city_tiles_np[neural_e, neural_s]
                    ut = env.unit_tiles_np[neural_e, neural_s]
                    al = env.alive_np[neural_e, neural_s]

                    buf_spatial[t] = sp.astype(np.float16, copy=False)
                    buf_global[t] = gl
                    buf_masks[t] = mk
                    buf_city_tiles[t] = ct.astype(np.int16, copy=False)
                    buf_unit_tiles[t] = ut.astype(np.int16, copy=False)
                    buf_alive[t] = al.astype(np.float32)

                    sp_t = torch.from_numpy(sp).to(device, non_blocking=True)
                    gl_t = torch.from_numpy(gl).to(device, non_blocking=True)
                    mk_t = torch.from_numpy(mk).to(device, non_blocking=True)
                    ct_t = torch.from_numpy(ct).to(device, non_blocking=True)
                    ut_t = torch.from_numpy(ut).to(device, non_blocking=True)

                    with torch.amp.autocast(
                        device_type=device.type, dtype=torch.bfloat16, enabled=use_bf16
                    ):
                        out = model(sp_t, gl_t, city_tiles=ct_t, unit_tiles=ut_t)

                    flat_act, lp, _, _, _ = evaluate_policy_heads(out, mk_t)
                    val = out["value"].float()

                    act_np = flat_act.cpu().numpy()
                    buf_actions[t] = act_np
                    buf_logprobs[t] = lp.cpu().numpy()
                    buf_values[t] = val.cpu().numpy()

                    act_full[neural_e, neural_s] = act_np
                    env.step(act_full)

                    raw_rew = env.reward_np[neural_e, neural_s]
                    dones_env = env.done_np
                    dones_slot = dones_env[neural_e]

                    # Shaped PPO reward calibrated near [0, 1] so BC sigmoid Value Net stays aligned:
                    # raw_rew already contains delta_vp + (-1 on elim) + (+10 on win).
                    # Separate terminal win/rank signal cleanly from dense delta_vp.
                    shaped = np.clip(raw_rew, -20.0, 20.0) * args.vp_reward_scale
                    if dones_env.any():
                        lw = env.last_winners_np[neural_e, neural_s]
                        lr = env.last_ranks_np[neural_e, neural_s]
                        done_mask = dones_slot != 0
                        won_mask = done_mask & (lw != 0)
                        # Strip raw +10 win bonus from shaped and apply dense rank-based terminal reward
                        shaped[won_mask] -= 10.0 * args.vp_reward_scale
                        rank_rewards = np.array(
                            [0.0, args.win_reward, args.rank2_reward, 0.20, 0.05, 0.0, 0.0],
                            dtype=np.float32,
                        )
                        shaped[done_mask] += rank_rewards[np.clip(lr[done_mask], 0, 6)]
                        shaped[won_mask] += 0.25

                        ep_count += int(done_mask.sum())
                        ep_wins += int(won_mask.sum())
                        ep_top2 += int((done_mask & (lr <= 2)).sum())
                        ep_rank_sum += int(lr[done_mask].sum())

                    buf_rewards[t] = shaped
                    buf_dones[t] = dones_slot.astype(np.float32)

                # Bootstrap final value
                sp_last = torch.from_numpy(env.spatial_np[neural_e, neural_s]).to(device)
                gl_last = torch.from_numpy(env.global_np[neural_e, neural_s]).to(device)
                with torch.amp.autocast(
                    device_type=device.type, dtype=torch.bfloat16, enabled=use_bf16
                ):
                    next_value = model(sp_last, gl_last)["value"].float().cpu().numpy()

            # 2. GAE advantages & returns
            advantages = np.zeros((T, n_slots), dtype=np.float32)
            last_gae = np.zeros(n_slots, dtype=np.float32)
            for t in reversed(range(T)):
                next_non_term = 1.0 - buf_dones[t]
                next_v = next_value if t == T - 1 else buf_values[t + 1]
                delta = buf_rewards[t] + args.gamma * next_v * next_non_term - buf_values[t]
                last_gae = delta + args.gamma * args.gae_lambda * next_non_term * last_gae
                advantages[t] = last_gae
            returns = np.clip(advantages + buf_values, 0.0, 1.5)

            # Flatten active (alive) transitions only
            flat_alive = buf_alive.reshape(-1) > 0.5
            active_idx = np.flatnonzero(flat_alive)
            if len(active_idx) < args.minibatch_size:
                active_idx = np.arange(T * n_slots)

            f_sp = buf_spatial.reshape(-1, MAP_HEIGHT, MAP_WIDTH, SPATIAL_C)
            f_gl = buf_global.reshape(-1, GLOBAL_DIM)
            f_mk = buf_masks.reshape(-1, MASK_LEN)
            f_ct = buf_city_tiles.reshape(-1, MAX_CITIES)
            f_ut = buf_unit_tiles.reshape(-1, MAX_UNITS)
            f_act = buf_actions.reshape(-1, ACTION_DIM)
            f_lp = buf_logprobs.reshape(-1)
            f_adv = advantages.reshape(-1)
            f_ret = returns.reshape(-1)

            adv_active = f_adv[active_idx]
            adv_mean = float(adv_active.mean())
            adv_std = float(adv_active.std()) + 1e-8

            # 3. PPO minibatch updates (keep BatchNorm2d in eval mode so rollout/update stats match)
            model.train()
            _freeze_batchnorm_eval(model)
            pg_loss_sum = 0.0
            vf_loss_sum = 0.0
            ent_sum = 0.0
            kl_sum = 0.0
            clipfrac_sum = 0.0
            n_mb = 0

            for _ in range(args.ppo_epochs):
                perm = np.random.permutation(active_idx)
                for start in range(0, len(perm), args.minibatch_size):
                    mb = perm[start : start + args.minibatch_size]
                    if len(mb) < 8:
                        continue

                    sp_t = torch.from_numpy(f_sp[mb].astype(np.float32)).to(device, non_blocking=True)
                    gl_t = torch.from_numpy(f_gl[mb]).to(device, non_blocking=True)
                    mk_t = torch.from_numpy(f_mk[mb]).to(device, non_blocking=True)
                    ct_t = torch.from_numpy(f_ct[mb].astype(np.int32)).to(device, non_blocking=True)
                    ut_t = torch.from_numpy(f_ut[mb].astype(np.int32)).to(device, non_blocking=True)
                    act_t = torch.from_numpy(f_act[mb]).to(device, non_blocking=True)
                    old_lp_t = torch.from_numpy(f_lp[mb]).to(device, non_blocking=True)
                    adv_t = torch.from_numpy((f_adv[mb] - adv_mean) / adv_std).to(device, non_blocking=True)
                    ret_t = torch.from_numpy(f_ret[mb]).to(device, non_blocking=True)

                    optimizer.zero_grad(set_to_none=True)
                    with torch.amp.autocast(
                        device_type=device.type, dtype=torch.bfloat16, enabled=use_bf16
                    ):
                        out = model(sp_t, gl_t, city_tiles=ct_t, unit_tiles=ut_t)
                        ref_out = None
                        if ref_model is not None:
                            with torch.no_grad():
                                ref_out = ref_model(sp_t, gl_t, city_tiles=ct_t, unit_tiles=ut_t)

                    _, new_lp, ent, bc_kl, active_slots = evaluate_policy_heads(
                        out, mk_t, act_t, ref_out, kl_entity_heads=kl_entity_heads
                    )
                    log_ratio = ((new_lp - old_lp_t) / active_slots).clamp(-10.0, 10.0)
                    ratio = log_ratio.exp()

                    pg1 = -adv_t * ratio
                    pg2 = -adv_t * ratio.clamp(1.0 - args.clip_coef, 1.0 + args.clip_coef)
                    pg_loss = torch.max(pg1, pg2).mean()

                    val_pred = out["value"].float()
                    vf_loss = F.smooth_l1_loss(val_pred, ret_t)

                    ent_mean = (ent / active_slots).mean()
                    kl_mean = (bc_kl / active_slots).mean()
                    loss = (
                        pg_loss
                        + args.vf_coef * vf_loss
                        - args.ent_coef * ent_mean
                        + args.bc_kl_coef * kl_mean
                    )

                    loss.backward()
                    torch.nn.utils.clip_grad_norm_(model.parameters(), args.grad_clip)
                    optimizer.step()

                    pg_loss_sum += float(pg_loss.detach().item())
                    vf_loss_sum += float(vf_loss.detach().item())
                    ent_sum += float(ent_mean.detach().item())
                    kl_sum += float(kl_mean.detach().item())
                    clipfrac_sum += float(((ratio - 1.0).abs() > args.clip_coef).float().mean().item())
                    n_mb += 1

            u_sec = time.perf_counter() - u_t0
            row: Dict[str, Any] = {
                "update": update,
                "sec": round(u_sec, 2),
                "env_turns_s": round((n_envs * T) / max(u_sec, 1e-6), 1),
                "pg_loss": round(pg_loss_sum / max(n_mb, 1), 4),
                "vf_loss": round(vf_loss_sum / max(n_mb, 1), 4),
                "entropy": round(ent_sum / max(n_mb, 1), 3),
                "bc_kl": round(kl_sum / max(n_mb, 1), 3),
                "clipfrac": round(clipfrac_sum / max(n_mb, 1), 3),
                "ep_count": ep_count,
                "ep_win_rate": round(ep_wins / ep_count, 3) if ep_count > 0 else None,
                "ep_top2_rate": round(ep_top2 / ep_count, 3) if ep_count > 0 else None,
                "ep_mean_rank": round(ep_rank_sum / ep_count, 2) if ep_count > 0 else None,
            }

            if args.eval_every > 0 and (update % args.eval_every == 0 or update == args.updates):
                ev = evaluate_model_vs_hard(
                    model=model,
                    device=device,
                    games=args.eval_games,
                    num_envs=min(12, args.eval_games),
                    seed=args.eval_seed,
                    turn_limit=args.turn_limit,
                    opponent=args.eval_opponent,
                    agent_mode=args.eval_agent_mode or args.agent_mode,
                    deterministic=True,
                )
                row["eval"] = ev
                score = ev["win_rate"] * 10.0 - ev["mean_rank"]
                if score > best_eval_score:
                    best_eval_score = score
                    best_ckpt = {
                        "update": update,
                        "schema_version": SCHEMA_VERSION,
                        "model_config": config.to_dict(),
                        "model_state_dict": model.state_dict(),
                        "eval": ev,
                    }
                    torch.save(best_ckpt, out_dir / "ppo_best.pt")
                print(
                    f"  [eval@{update:03d}] vs {ev['opponent']}: "
                    f"win={ev['wins']}/{ev['games']} ({ev['win_rate']*100:.1f}%) "
                    f"top2={ev['top2_rate']*100:.1f}% rank={ev['mean_rank']:.2f}",
                    flush=True,
                )

            history.append(row)
            print(
                f"  upd {update:03d}/{args.updates:03d} ({u_sec:4.1f}s, {row['env_turns_s']:5.1f} et/s) | "
                f"pg={row['pg_loss']:+.4f} vf={row['vf_loss']:.4f} ent={row['entropy']:.2f} "
                f"kl={row['bc_kl']:.2f} clip={row['clipfrac']:.2f} | "
                f"eps={ep_count} win={row['ep_win_rate']} rank={row['ep_mean_rank']}",
                flush=True,
            )

            torch.save(
                {
                    "update": update,
                    "schema_version": SCHEMA_VERSION,
                    "model_config": config.to_dict(),
                    "model_state_dict": model.state_dict(),
                    "metrics": row,
                },
                out_dir / "ppo_last.pt",
            )

    summary: Dict[str, Any] = {
        "schema_version": SCHEMA_VERSION,
        "elapsed_sec": round(time.perf_counter() - t_start, 2),
        "updates": args.updates,
        "best_eval_score": best_eval_score,
        "history": history,
    }
    if args.export_int8:
        best_path = out_dir / "ppo_best.pt"
        if best_path.exists():
            best_ckpt = torch.load(best_path, map_location=device, weights_only=True)
            model.load_state_dict(best_ckpt["model_state_dict"])
        q_info = export_quantized_weights(model, out_dir / "ppo_policy_value_int8.lqw")
        summary["quantized_export"] = q_info
        print(
            f"[ppo] exported INT8 weights -> {q_info['output_path']} "
            f"({q_info['quantized_bytes'] / 1e6:.2f} MB)",
            flush=True,
        )

    (out_dir / "ppo_metrics.json").write_text(json.dumps(summary, indent=2), encoding="utf-8")
    return summary


def build_arg_parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(description="Stage B: Masked PPO self-play + Hard AI league trainer.")
    p.add_argument("--init-checkpoint", type=str, default=None, help="BC warm-start .pt checkpoint.")
    p.add_argument(
        "--entity-aligned",
        action="store_true",
        help="Use per-city and per-unit local Conv2d spatial gather heads.",
    )
    p.add_argument("--out-dir", type=str, default="runs/ppo_stage_b")
    p.add_argument("--num-envs", type=int, default=16)
    p.add_argument("--hard-seats", type=int, default=3, help="Number of fast scripted Hard AI seats per 6p env (0..5).")
    p.add_argument("--rollout-steps", type=int, default=64)
    p.add_argument("--turn-limit", type=int, default=300)
    p.add_argument("--updates", type=int, default=50)
    p.add_argument("--ppo-epochs", type=int, default=3)
    p.add_argument("--minibatch-size", type=int, default=256)
    p.add_argument("--lr", type=float, default=1e-4)
    p.add_argument("--weight-decay", type=float, default=1e-4)
    p.add_argument("--gamma", type=float, default=0.995)
    p.add_argument("--gae-lambda", type=float, default=0.95)
    p.add_argument("--clip-coef", type=float, default=0.2)
    p.add_argument("--vf-coef", type=float, default=0.5)
    p.add_argument("--ent-coef", type=float, default=0.005)
    p.add_argument("--bc-kl-coef", type=float, default=0.02)
    p.add_argument("--grad-clip", type=float, default=0.5)
    p.add_argument("--vp-reward-scale", type=float, default=0.003)
    p.add_argument("--win-reward", type=float, default=1.0)
    p.add_argument("--rank2-reward", type=float, default=0.3)
    p.add_argument(
        "--agent-mode",
        type=str,
        default="neural",
        choices=("neural", "hybrid_fast", "hybrid_full"),
        help="Neural seat controller mode (pure neural vs hybrid macro-commander).",
    )
    p.add_argument(
        "--opponent",
        type=str,
        default="hard_scripted",
        choices=("hard_scripted", "hard_fast_full", "hard_full"),
        help="Opponent AI mode for non-neural seats.",
    )
    p.add_argument(
        "--eval-agent-mode",
        type=str,
        default=None,
        choices=("neural", "hybrid_fast", "hybrid_full"),
        help="Optional override agent mode during periodic eval (defaults to --agent-mode).",
    )
    p.add_argument(
        "--init-keep-bias",
        type=float,
        default=0.0,
        help="Initial logit bias added to action 0 (Keep Hard AI) on fresh hybrid policies.",
    )
    p.add_argument("--eval-every", type=int, default=10)
    p.add_argument("--eval-games", type=int, default=24)
    p.add_argument("--eval-seed", type=int, default=8200001)
    p.add_argument(
        "--eval-opponent",
        type=str,
        default="hard_scripted",
        choices=("hard_scripted", "hard_fast_full", "hard_full"),
    )
    p.add_argument("--export-int8", action="store_true")
    p.add_argument("--device", type=str, default="auto", choices=("auto", "cpu", "cuda"))
    p.add_argument("--amp", type=str, default="auto", choices=("auto", "bf16", "off"))
    p.add_argument("--seed", type=int, default=42)
    return p


def main() -> int:
    args = build_arg_parser().parse_args()
    train_ppo(args)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
