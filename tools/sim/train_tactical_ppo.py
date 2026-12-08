#!/usr/bin/env python3
"""Gen 2 Entity-Attention Transformer + optional Behavior-Cloning Warm-Start + PPO (#1122).

Requires PyTorch >= 2.0 (uses `torch.load(..., weights_only=True)`).
Matches `tactical_rl_env.rs` (`FEAT_DIM = 24`, `NUM_ACTIONS = 12`).
Supports:
  - `--bc-steps N`: collect winning scripted-macro episodes (smart-charge/ranged-city/kill-confirm/retreat)
    and pretrain the Transformer with supervised cross-entropy before PPO fine-tuning.
  - `--d-model`, `--layers`, `--updates`, `--capture-bonus`, `--ent-coef`.
  - Evaluates float and INT8-quantized best checkpoints on 256 held-out SYNTH + 128 held-out REAL positions.
"""

from __future__ import annotations

import argparse
import json
import struct
import subprocess
import time

import numpy as np
import torch
import torch.nn as nn
import torch.nn.functional as F
from torch.distributions import Categorical

MAX_ENTITIES = 16
FEAT_DIM = 24
MAX_OWN = 8
NUM_ACTIONS = 12

OBS_PER_ENV_BYTES = (
    MAX_ENTITIES * FEAT_DIM * 4
    + MAX_ENTITIES
    + MAX_OWN * 4
    + MAX_OWN * NUM_ACTIONS
)
META_PER_ENV_BYTES = 4 + 1 + 24


class RustBatchedEnv:
    def __init__(self, bin_path: str, n_envs: int, seed: int, is_eval: bool = False, mode: str = "synth", capture_bonus: float = 6.5, loss_weight: float = 0.5):
        cmd = [bin_path, "--envs", str(n_envs), "--seed", str(seed), "--capture-bonus", str(capture_bonus), "--loss-weight", str(loss_weight)]
        if is_eval:
            cmd.append("--eval")
        if mode == "real":
            cmd.append("--real")
        elif mode == "mix":
            cmd.append("--mix")
        self.n_envs = n_envs
        self.proc = subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, bufsize=0)

    def _read_exact(self, n: int) -> bytes:
        chunks = []
        rem = n
        while rem > 0:
            chunk = self.proc.stdout.read(rem)
            if not chunk:
                raise EOFError("tactical_rl_env_v2 exited unexpectedly")
            chunks.append(chunk)
            rem -= len(chunk)
        return b"".join(chunks)

    def _parse_obs(self, raw: bytes):
        ents = np.empty((self.n_envs, MAX_ENTITIES, FEAT_DIM), dtype=np.float32)
        emask = np.empty((self.n_envs, MAX_ENTITIES), dtype=np.uint8)
        own_slots = np.empty((self.n_envs, MAX_OWN), dtype=np.int32)
        amasks = np.empty((self.n_envs, MAX_OWN, NUM_ACTIONS), dtype=np.uint8)

        mv = memoryview(raw)
        off = 0
        e_sz = MAX_ENTITIES * FEAT_DIM * 4
        m_sz = MAX_ENTITIES
        s_sz = MAX_OWN * 4
        a_sz = MAX_OWN * NUM_ACTIONS
        for i in range(self.n_envs):
            ents[i] = np.frombuffer(mv[off : off + e_sz], dtype=np.float32).reshape(MAX_ENTITIES, FEAT_DIM)
            off += e_sz
            emask[i] = np.frombuffer(mv[off : off + m_sz], dtype=np.uint8)
            off += m_sz
            own_slots[i] = np.frombuffer(mv[off : off + s_sz], dtype=np.int32)
            off += s_sz
            amasks[i] = np.frombuffer(mv[off : off + a_sz], dtype=np.uint8).reshape(MAX_OWN, NUM_ACTIONS)
            off += a_sz
        return ents, emask, own_slots, amasks

    def reset(self):
        self.proc.stdin.write(b"\x00")
        self.proc.stdin.flush()
        return self._parse_obs(self._read_exact(self.n_envs * OBS_PER_ENV_BYTES))

    def step(self, actions: np.ndarray):
        self.proc.stdin.write(b"\x01" + actions.astype(np.uint8).tobytes())
        self.proc.stdin.flush()
        meta_raw = self._read_exact(self.n_envs * META_PER_ENV_BYTES)
        obs_raw = self._read_exact(self.n_envs * OBS_PER_ENV_BYTES)

        rewards = np.empty(self.n_envs, dtype=np.float32)
        dones = np.empty(self.n_envs, dtype=np.uint8)
        infos = np.empty((self.n_envs, 6), dtype=np.float32)
        off = 0
        for i in range(self.n_envs):
            r, d, i0, i1, i2, i3, i4, i5 = struct.unpack_from("<fBffffff", meta_raw, off)
            off += META_PER_ENV_BYTES
            rewards[i] = r
            dones[i] = d
            infos[i] = (i0, i1, i2, i3, i4, i5)
        return self._parse_obs(obs_raw), rewards, dones, infos

    def close(self):
        try:
            self.proc.stdin.write(b"\xff")
            self.proc.stdin.flush()
        except Exception:
            pass
        self.proc.terminate()
        self.proc.wait(timeout=5)


class EntityAttentionPolicy(nn.Module):
    def __init__(self, feat_dim: int = FEAT_DIM, d_model: int = 64, nhead: int = 4, nlayers: int = 2):
        super().__init__()
        self.enc = nn.Sequential(
            nn.Linear(feat_dim, d_model),
            nn.ReLU(),
            nn.Linear(d_model, d_model),
        )
        layer = nn.TransformerEncoderLayer(
            d_model=d_model,
            nhead=nhead,
            dim_feedforward=d_model * 2,
            dropout=0.0,
            activation="relu",
            batch_first=True,
            norm_first=True,
        )
        self.transformer = nn.TransformerEncoder(layer, num_layers=nlayers, enable_nested_tensor=False)
        self.policy_head = nn.Linear(d_model, NUM_ACTIONS)
        self.value_head = nn.Sequential(
            nn.Linear(d_model, d_model),
            nn.ReLU(),
            nn.Linear(d_model, 1),
        )

    def forward(self, ents: torch.Tensor, emask: torch.Tensor, own_slots: torch.Tensor, amasks: torch.Tensor):
        B = ents.shape[0]
        h = self.enc(ents)
        pad_mask = emask == 0
        pad_mask[:, 0] = False
        h = self.transformer(h, src_key_padding_mask=pad_mask)

        alive = own_slots >= 0
        safe_slots = own_slots.clamp(min=0).unsqueeze(-1).expand(B, MAX_OWN, h.shape[-1])
        own_h = torch.gather(h, 1, safe_slots)
        logits = self.policy_head(own_h)
        safe_amasks = amasks.clone()
        empty_rows = safe_amasks.sum(dim=-1) == 0
        safe_amasks[empty_rows, 0] = 1
        logits = logits.masked_fill(safe_amasks == 0, -1e4)

        valid_f = (emask > 0).float().unsqueeze(-1)
        pooled = (h * valid_f).sum(dim=1) / valid_f.sum(dim=1).clamp(min=1.0)
        value = self.value_head(pooled).squeeze(-1)
        return logits, value, alive


def heuristic_teacher_actions(ents: np.ndarray, own_slots: np.ndarray, amasks: np.ndarray) -> np.ndarray:
    """Strong tactical macro teacher for BC warm-start (uses only visible entity features)."""
    B = ents.shape[0]
    acts = np.zeros((B, MAX_OWN), dtype=np.uint8)
    for b in range(B):
        for i in range(MAX_OWN):
            s = own_slots[b, i]
            if s < 0:
                continue
            f = ents[b, s]
            hp = f[6]
            city_low = f[7] > 0.5
            ranged = f[9] > 0.01
            city_win = f[20]
            enemy_win = f[21]
            # Wounded unit retreats unless city is about to fall
            if hp < 0.30 and not city_low:
                acts[b, i] = 6
            elif ranged:
                # Ranged: kill-confirm if high odds, else hammer city
                if enemy_win >= 0.65 and amasks[b, i, 11] == 1:
                    acts[b, i] = 11
                elif amasks[b, i, 8] == 1:
                    acts[b, i] = 8
                else:
                    acts[b, i] = 7
            else:
                # Melee: kill-confirm exposed enemy, else smart-charge city
                if enemy_win >= 0.70 and amasks[b, i, 11] == 1:
                    acts[b, i] = 11
                elif city_low or city_win >= 0.50:
                    acts[b, i] = 1
                else:
                    acts[b, i] = 9
    return acts


def bc_warmstart(model: EntityAttentionPolicy, train_env: RustBatchedEnv, device: torch.device, n_steps: int = 80):
    """Collect winning/high-return trajectories from heuristic teacher & pretrain policy."""
    print(f"Running Behavior-Cloning warm-start ({n_steps} env steps)...", flush=True)
    ents, emask, own_slots, amasks = train_env.reset()
    B = ents.shape[0]
    ep_buf = [[] for _ in range(B)]
    saved = []

    for _ in range(n_steps):
        acts = heuristic_teacher_actions(ents, own_slots, amasks)
        for b in range(B):
            ep_buf[b].append((ents[b].copy(), emask[b].copy(), own_slots[b].copy(), amasks[b].copy(), acts[b].copy()))
        (ents, emask, own_slots, amasks), _, dones, infos = train_env.step(acts)
        for b in range(B):
            if dones[b] > 0:
                captured = infos[b, 0] > 0.5
                net_ex = infos[b, 3] - infos[b, 2]
                if captured or net_ex >= 0.0:
                    saved.extend(ep_buf[b])
                ep_buf[b] = []

    if len(saved) < 256:
        print(f"BC warm-start collected only {len(saved)} transitions; skipping.", flush=True)
        return

    print(f"BC warm-start: {len(saved):,} winning/positive-exchange transitions collected.", flush=True)
    b_ents = torch.tensor(np.stack([x[0] for x in saved]), dtype=torch.float32, device=device)
    b_emask = torch.tensor(np.stack([x[1] for x in saved]), dtype=torch.uint8, device=device)
    b_slots = torch.tensor(np.stack([x[2] for x in saved]), dtype=torch.long, device=device)
    b_amasks = torch.tensor(np.stack([x[3] for x in saved]), dtype=torch.uint8, device=device)
    b_acts = torch.tensor(np.stack([x[4] for x in saved]), dtype=torch.long, device=device)

    opt = torch.optim.Adam(model.parameters(), lr=1e-3)
    model.train()
    N = len(saved)
    for ep in range(12):
        perm = torch.randperm(N, device=device)
        tot_loss, nb = 0.0, 0
        for s in range(0, N, 512):
            idx = perm[s : s + 512]
            logits, _, alive = model(b_ents[idx], b_emask[idx], b_slots[idx], b_amasks[idx])
            loss = F.cross_entropy(logits[alive], b_acts[idx][alive])
            opt.zero_grad()
            loss.backward()
            opt.step()
            tot_loss += float(loss.item())
            nb += 1
        if ep in (0, 5, 11):
            print(f"  BC epoch {ep + 1:2d}/12: ce_loss={tot_loss / max(1, nb):.4f}", flush=True)


@torch.no_grad()
def evaluate_policy(model: EntityAttentionPolicy, eval_env: RustBatchedEnv, device: torch.device, n_eval: int):
    model.eval()
    ents, emask, own_slots, amasks = eval_env.reset()
    finished = np.zeros(n_eval, dtype=np.bool_)
    final_infos = np.zeros((n_eval, 6), dtype=np.float32)

    for _ in range(12):
        if np.all(finished):
            break
        logits, _, _ = model(
            torch.tensor(ents, dtype=torch.float32, device=device),
            torch.tensor(emask, dtype=torch.uint8, device=device),
            torch.tensor(own_slots, dtype=torch.long, device=device),
            torch.tensor(amasks, dtype=torch.uint8, device=device),
        )
        actions = logits.argmax(dim=-1).cpu().numpy().astype(np.uint8)
        (ents, emask, own_slots, amasks), _, dones, infos = eval_env.step(actions)
        newly_done = (~finished) & (dones > 0)
        final_infos[newly_done] = infos[newly_done]
        finished |= newly_done

    final_infos[~finished] = infos[~finished]
    caps = final_infos[:, 0] > 0.5
    return {
        "capture_rate_pct": round(float(np.mean(caps) * 100.0), 2),
        "captures": int(np.sum(caps)),
        "n_eval": n_eval,
        "mean_cap_turn": round(float(np.mean(final_infos[caps, 1])) if np.any(caps) else 0.0, 2),
        "mean_own_loss": round(float(np.mean(final_infos[:, 2])), 1),
        "mean_enemy_kill": round(float(np.mean(final_infos[:, 3])), 1),
        "net_exchange": round(float(np.mean(final_infos[:, 3]) - np.mean(final_infos[:, 2])), 1),
    }


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--env-bin", required=True)
    ap.add_argument("--n-envs", type=int, default=96)
    ap.add_argument("--n-eval-synth", type=int, default=256)
    ap.add_argument("--n-eval-real", type=int, default=128)
    ap.add_argument("--steps-per-update", type=int, default=24)
    ap.add_argument("--updates", type=int, default=480)
    ap.add_argument("--lr", type=float, default=4e-4)
    ap.add_argument("--d-model", type=int, default=64)
    ap.add_argument("--layers", type=int, default=2)
    ap.add_argument("--capture-bonus", type=float, default=6.5)
    ap.add_argument("--loss-weight", type=float, default=0.5)
    ap.add_argument("--ent-coef", type=float, default=0.012)
    ap.add_argument("--init-weights", default="")
    ap.add_argument("--bc-steps", type=int, default=80)
    ap.add_argument("--out-report", default="/content/tactical_v2_report.json")
    ap.add_argument("--out-weights", default="/content/tactical_v2_best.pt")
    args = ap.parse_args()

    t0 = time.time()
    device = torch.device("cuda" if torch.cuda.is_available() else "cpu")
    print(f"Device: {device}" + (f" ({torch.cuda.get_device_name(0)})" if device.type == "cuda" else ""))

    base_synth = subprocess.check_output(
        [args.env_bin, "--eval-baselines", "--n", str(args.n_eval_synth), "--seed", "900001"],
        text=True,
    )
    print(base_synth.strip())
    base_real = subprocess.check_output(
        [args.env_bin, "--eval-baselines", "--real", "--n", str(args.n_eval_real), "--seed", "600001"],
        text=True,
    )
    print(base_real.strip())

    train_env = RustBatchedEnv(args.env_bin, args.n_envs, seed=100001, is_eval=False, mode="mix", capture_bonus=args.capture_bonus, loss_weight=args.loss_weight)
    eval_synth_env = RustBatchedEnv(args.env_bin, args.n_eval_synth, seed=900001, is_eval=True, mode="synth")
    eval_real_env = RustBatchedEnv(args.env_bin, args.n_eval_real, seed=600001, is_eval=True, mode="real")

    model = EntityAttentionPolicy(feat_dim=FEAT_DIM, d_model=args.d_model, nlayers=args.layers).to(device)
    n_params = sum(p.numel() for p in model.parameters())
    print(f"\nGen2 Model: d={args.d_model}, L={args.layers}, {n_params:,} params, cap_bonus={args.capture_bonus}, loss_w={args.loss_weight}, ent={args.ent_coef}, bc_steps={args.bc_steps}")

    if args.init_weights:
        print(f"Warm-starting from {args.init_weights}...", flush=True)
        model.load_state_dict(torch.load(args.init_weights, map_location=device, weights_only=True))
    elif args.bc_steps > 0:
        bc_warmstart(model, train_env, device, n_steps=args.bc_steps)

    init_synth = evaluate_policy(model, eval_synth_env, device, args.n_eval_synth)
    init_real = evaluate_policy(model, eval_real_env, device, args.n_eval_real)
    print(f"Update   0 (post-BC) SYNTH: {init_synth}")
    print(f"Update   0 (post-BC) REAL : {init_real}")

    opt = torch.optim.Adam(model.parameters(), lr=args.lr, eps=1e-5)
    sched = torch.optim.lr_scheduler.CosineAnnealingLR(opt, T_max=args.updates, eta_min=5e-5)

    B, T = args.n_envs, args.steps_per_update
    gamma, gae_lambda = 0.98, 0.95
    clip_eps, ent_coef, vf_coef = 0.2, args.ent_coef, 0.5

    ents, emask, own_slots, amasks = train_env.reset()
    best_eval = {"synth": init_synth, "real": init_real}
    best_score = (init_synth["capture_rate_pct"] + init_real["capture_rate_pct"]) * 2.5 + (init_synth["net_exchange"] + init_real["net_exchange"]) * 0.1
    torch.save(model.state_dict(), args.out_weights)
    history = [{"update": 0, "turns": 0, "elapsed_sec": round(time.time() - t0, 1), "synth": init_synth, "real": init_real}]

    for upd in range(1, args.updates + 1):
        model.eval()
        buf_ents = np.zeros((T, B, MAX_ENTITIES, FEAT_DIM), dtype=np.float32)
        buf_emask = np.zeros((T, B, MAX_ENTITIES), dtype=np.uint8)
        buf_slots = np.zeros((T, B, MAX_OWN), dtype=np.int32)
        buf_amasks = np.zeros((T, B, MAX_OWN, NUM_ACTIONS), dtype=np.uint8)
        buf_actions = np.zeros((T, B, MAX_OWN), dtype=np.int64)
        buf_logp = np.zeros((T, B), dtype=np.float32)
        buf_vals = np.zeros((T, B), dtype=np.float32)
        buf_rews = np.zeros((T, B), dtype=np.float32)
        buf_dones = np.zeros((T, B), dtype=np.float32)

        for step in range(T):
            buf_ents[step], buf_emask[step], buf_slots[step], buf_amasks[step] = ents, emask, own_slots, amasks
            with torch.no_grad():
                logits, val, alive = model(
                    torch.tensor(ents, dtype=torch.float32, device=device),
                    torch.tensor(emask, dtype=torch.uint8, device=device),
                    torch.tensor(own_slots, dtype=torch.long, device=device),
                    torch.tensor(amasks, dtype=torch.uint8, device=device),
                )
                dist = Categorical(logits=logits)
                act = dist.sample()
                lp = (dist.log_prob(act) * alive.float()).sum(dim=-1)
            act_np = act.cpu().numpy().astype(np.uint8)
            buf_actions[step] = act_np
            buf_logp[step] = lp.cpu().numpy()
            buf_vals[step] = val.cpu().numpy()
            (ents, emask, own_slots, amasks), rews, dones, _ = train_env.step(act_np)
            buf_rews[step] = rews
            buf_dones[step] = dones.astype(np.float32)

        with torch.no_grad():
            _, next_val, _ = model(
                torch.tensor(ents, dtype=torch.float32, device=device),
                torch.tensor(emask, dtype=torch.uint8, device=device),
                torch.tensor(own_slots, dtype=torch.long, device=device),
                torch.tensor(amasks, dtype=torch.uint8, device=device),
            )
            next_val_np = next_val.cpu().numpy()

        adv = np.zeros((T, B), dtype=np.float32)
        last_gae = np.zeros(B, dtype=np.float32)
        for t in reversed(range(T)):
            nv = next_val_np if t == T - 1 else buf_vals[t + 1]
            nonterm = 1.0 - buf_dones[t]
            delta = buf_rews[t] + gamma * nv * nonterm - buf_vals[t]
            last_gae = delta + gamma * gae_lambda * nonterm * last_gae
            adv[t] = last_gae
        ret = adv + buf_vals

        N = T * B
        f_ents = torch.tensor(buf_ents.reshape(N, MAX_ENTITIES, FEAT_DIM), device=device)
        f_emask = torch.tensor(buf_emask.reshape(N, MAX_ENTITIES), device=device)
        f_slots = torch.tensor(buf_slots.reshape(N, MAX_OWN), dtype=torch.long, device=device)
        f_amasks = torch.tensor(buf_amasks.reshape(N, MAX_OWN, NUM_ACTIONS), device=device)
        f_acts = torch.tensor(buf_actions.reshape(N, MAX_OWN), dtype=torch.long, device=device)
        f_old_lp = torch.tensor(buf_logp.reshape(N), device=device)
        f_adv = torch.tensor(adv.reshape(N), device=device)
        f_adv = (f_adv - f_adv.mean()) / (f_adv.std() + 1e-8)
        f_ret = torch.tensor(ret.reshape(N), device=device)

        model.train()
        for _ in range(4):
            perm = torch.randperm(N, device=device)
            for s in range(0, N, 512):
                idx = perm[s : s + 512]
                logits, val, alive = model(f_ents[idx], f_emask[idx], f_slots[idx], f_amasks[idx])
                dist = Categorical(logits=logits)
                new_lp = (dist.log_prob(f_acts[idx]) * alive.float()).sum(dim=-1)
                ent = (dist.entropy() * alive.float()).sum(dim=-1) / alive.float().sum(dim=-1).clamp(min=1.0)
                ratio = (new_lp - f_old_lp[idx]).exp()
                p_loss = -torch.min(ratio * f_adv[idx], ratio.clamp(1.0 - clip_eps, 1.0 + clip_eps) * f_adv[idx]).mean()
                v_loss = F.mse_loss(val, f_ret[idx])
                loss = p_loss + vf_coef * v_loss - ent_coef * ent.mean()
                opt.zero_grad()
                loss.backward()
                nn.utils.clip_grad_norm_(model.parameters(), 0.5)
                opt.step()
        sched.step()

        if upd % 40 == 0 or upd == args.updates:
            ev_s = evaluate_policy(model, eval_synth_env, device, args.n_eval_synth)
            ev_r = evaluate_policy(model, eval_real_env, device, args.n_eval_real)
            elapsed = time.time() - t0
            turns_total = upd * T * B
            print(
                f"Update {upd:3d}/{args.updates} ({turns_total:,} turns, {elapsed:.0f}s) | "
                f"SYNTH cap={ev_s['capture_rate_pct']:.2f}% net={ev_s['net_exchange']:+.1f} | "
                f"REAL cap={ev_r['capture_rate_pct']:.2f}% net={ev_r['net_exchange']:+.1f}",
                flush=True,
            )
            history.append({"update": upd, "turns": turns_total, "elapsed_sec": round(elapsed, 1), "synth": ev_s, "real": ev_r})
            score = (ev_s["capture_rate_pct"] + ev_r["capture_rate_pct"]) * 2.5 + (ev_s["net_exchange"] + ev_r["net_exchange"]) * 0.1
            if score > best_score:
                best_score = score
                best_eval = {"synth": ev_s, "real": ev_r}
                torch.save(model.state_dict(), args.out_weights)

    model.load_state_dict(torch.load(args.out_weights, map_location=device, weights_only=True))
    with torch.no_grad():
        for p in model.parameters():
            if p.ndim >= 2:
                scale = p.abs().max() / 127.0
                if scale > 0:
                    p.copy_(torch.round(p / scale) * scale)
    quant_s = evaluate_policy(model, eval_synth_env, device, args.n_eval_synth)
    quant_r = evaluate_policy(model, eval_real_env, device, args.n_eval_real)
    print(f"\nINT8-quantized best model SYNTH: {quant_s}")
    print(f"INT8-quantized best model REAL : {quant_r}")

    train_env.close()
    eval_synth_env.close()
    eval_real_env.close()

    report = {
        "gen": 2,
        "d_model": args.d_model,
        "layers": args.layers,
        "n_params": n_params,
        "bc_steps": args.bc_steps,
        "capture_bonus": args.capture_bonus,
        "total_turns": args.updates * T * B,
        "elapsed_sec": round(time.time() - t0, 1),
        "baselines_synth": base_synth.strip().splitlines(),
        "baselines_real": base_real.strip().splitlines(),
        "best_float_eval": best_eval,
        "best_int8_eval": {"synth": quant_s, "real": quant_r},
        "history": history,
    }
    with open(args.out_report, "w") as f:
        json.dump(report, f, indent=2)
    print(f"Saved report to {args.out_report}")


if __name__ == "__main__":
    main()
