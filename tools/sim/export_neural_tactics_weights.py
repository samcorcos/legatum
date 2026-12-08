#!/usr/bin/env python3
"""Export frozen Gen 4 tactical combat Transformer weights to pure-integer Q16 Rust (#1122 Step 2b).

Zero external Python dependencies (pure stdlib): reads the PyTorch ZIP archive using a strict
allowlisted unpickler after verifying the published SHA-256 digest (`28fa6ff8...`).

Emits `crates/ai/src/search/neural_tactics_weights.rs` containing:
  - `TRAINED_RULES_VERSION = 120`
  - `WEIGHTS_SHA256`
  - Per-tensor `i8` quantized 2D weights + `Q16` (`1 << 16`) `i32` scales and biases
  - Exact 257-entry `Q16` `exp(-x)` LUT for deterministic integer softmax
  - Per-decision golden vectors (exact Q16 inputs -> exact Q16 i32 output logits) verified
    against the FP32 reference for native + WASM bit-exact parity tests.
"""

import argparse
import collections
import hashlib
import io
import math
import pickle
import random
import struct
import zipfile

FROZEN_GEN4_SHA256 = "28fa6ff8f1d5516dc73540cd143d2133f83810d7b87e52ddc3858881181919fe"
TRAINED_RULES_VERSION = 120
VERIFIED_RULES_VERSION = 122
Q = 16
ONE = 1 << Q  # 65536
FEAT_DIM = 24
D_MODEL = 64
N_HEAD = 4
D_HEAD = D_MODEL // N_HEAD  # 16
D_FF = 128
NUM_ACTIONS = 12
MASKED_LOGIT = -10_000 * ONE

# Exact 257-entry Q16 exp(-x) LUT for x in [0, 8.0] (step = 8/256 = 1/32, i.e. Q16 >> 11)
EXP_LUT = [int(round(math.exp(-i / 32.0) * ONE)) for i in range(257)]


class _Storage:
    def __init__(self, key, dtype, size):
        self.key = key
        self.dtype = dtype
        self.size = size


def _rebuild_tensor_v2(storage, offset, size, stride, requires_grad, backward_hooks):
    return (storage, offset, size, stride)


class _SafeTorchUnpickler(pickle.Unpickler):
    def find_class(self, module, name):
        if (module, name) == ("collections", "OrderedDict"):
            return collections.OrderedDict
        if (module, name) == ("torch._utils", "_rebuild_tensor_v2"):
            return _rebuild_tensor_v2
        if module == "torch" and name.endswith("Storage"):
            return name
        raise pickle.UnpicklingError(f"Disallowed global: {module}.{name}")

    def persistent_load(self, pid):
        assert pid[0] == "storage"
        return _Storage(pid[2], pid[1], pid[4])


def load_pt_state_dict(path: str, expected_sha256: str) -> dict[str, tuple[tuple[int, ...], list[float]]]:
    actual = hashlib.sha256(open(path, "rb").read()).hexdigest()
    if expected_sha256 and actual != expected_sha256:
        raise ValueError(f"SHA-256 mismatch: got {actual}, expected {expected_sha256}")
    out = {}
    with zipfile.ZipFile(path) as z:
        prefix = z.namelist()[0].split("/")[0]
        sd = _SafeTorchUnpickler(io.BytesIO(z.read(f"{prefix}/data.pkl"))).load()
        for k, (st, off, sz, _strd) in sd.items():
            raw = z.read(f"{prefix}/data/{st.key}")
            n = 1
            for d in sz:
                n *= d
            vals = list(struct.unpack_from(f"<{n}f", raw, off * 4))
            out[k] = (tuple(sz), vals)
    return out


def quantize_weight(vals: list[float]) -> tuple[list[int], int]:
    max_abs = max((abs(v) for v in vals), default=0.0)
    if max_abs == 0.0:
        return [0] * len(vals), 0
    scale = max_abs / 127.0
    q_w = [max(-127, min(127, int(round(v / scale)))) for v in vals]
    scale_q16 = int(round(scale * ONE))
    return q_w, scale_q16


def quantize_vec(vals: list[float]) -> list[int]:
    return [int(round(v * ONE)) for v in vals]


# ---- Exact Q16 integer forward pass (mirrors Rust neural_tactics.rs bit-for-bit) ----

def i_trunc_div(num: int, den: int) -> int:
    """Signed truncation toward zero (matches Rust integer `/`)."""
    return num // den if num >= 0 else -((-num) // den)


def i_linear(x: list[int], w_i8: list[int], scale_q16: int, bias_q16: list[int], in_dim: int, out_dim: int) -> list[int]:
    out = [0] * out_dim
    for o in range(out_dim):
        base = o * in_dim
        acc = 0
        for i in range(in_dim):
            acc += x[i] * w_i8[base + i]
        out[o] = i_trunc_div(acc * scale_q16, ONE) + bias_q16[o]
    return out


def i_layernorm(x: list[int], gamma_q16: list[int], beta_q16: list[int]) -> list[int]:
    d = len(x)
    mean = i_trunc_div(sum(x), d)
    var_sum = 0
    for v in x:
        diff = v - mean
        var_sum += i_trunc_div(diff * diff, ONE)
    var_q16 = (var_sum // d) + 1
    std_q16 = max(1, math.isqrt(var_q16 << Q))
    out = [0] * d
    for i in range(d):
        norm = i_trunc_div((x[i] - mean) * ONE, std_q16)
        out[i] = i_trunc_div(norm * gamma_q16[i], ONE) + beta_q16[i]
    return out


def i_exp_neg_q16(neg_x_q16: int) -> int:
    if neg_x_q16 <= 0:
        return ONE
    if neg_x_q16 >= 8 * ONE:
        return 0
    idx = neg_x_q16 >> 11
    frac = neg_x_q16 & ((1 << 11) - 1)
    y0 = EXP_LUT[idx]
    y1 = EXP_LUT[idx + 1]
    return y0 - (((y0 - y1) * frac) >> 11)


def i_forward(ents_q16: list[list[int]], mask: list[int], own_slot: int, amask: list[int], qw: dict) -> list[int]:
    n = len(ents_q16)
    h = []
    for t in range(n):
        h1 = i_linear(ents_q16[t], qw["enc0_w"], qw["enc0_s"], qw["enc0_b"], FEAT_DIM, D_MODEL)
        h1 = [v if v > 0 else 0 for v in h1]
        h2 = i_linear(h1, qw["enc2_w"], qw["enc2_s"], qw["enc2_b"], D_MODEL, D_MODEL)
        h.append(h2)

    valid_idx = [t for t in range(n) if mask[t] != 0 or t == 0]

    for li in range(2):
        xn = [i_layernorm(h[t], qw[f"l{li}_n1_w"], qw[f"l{li}_n1_b"]) for t in range(n)]
        qkv = [i_linear(xn[t], qw[f"l{li}_qkv_w"], qw[f"l{li}_qkv_s"], qw[f"l{li}_qkv_b"], D_MODEL, 3 * D_MODEL) for t in range(n)]
        attn_cat = [[0] * D_MODEL for _ in range(n)]
        for head in range(N_HEAD):
            off = head * D_HEAD
            for qi in range(n):
                scores = []
                for ki in valid_idx:
                    dot = 0
                    for j in range(D_HEAD):
                        dot += qkv[qi][off + j] * qkv[ki][D_MODEL + off + j]
                    scores.append(i_trunc_div(dot, 4 * ONE))
                m_sc = max(scores)
                exps = [i_exp_neg_q16(m_sc - sc) for sc in scores]
                s_exp = max(1, sum(exps))
                for j in range(D_HEAD):
                    acc = 0
                    for idx_k, ki in enumerate(valid_idx):
                        acc += exps[idx_k] * qkv[ki][2 * D_MODEL + off + j]
                    attn_cat[qi][off + j] = i_trunc_div(acc, s_exp)

        for t in range(n):
            ao = i_linear(attn_cat[t], qw[f"l{li}_out_w"], qw[f"l{li}_out_s"], qw[f"l{li}_out_b"], D_MODEL, D_MODEL)
            h[t] = [h[t][j] + ao[j] for j in range(D_MODEL)]

        for t in range(n):
            xn2 = i_layernorm(h[t], qw[f"l{li}_n2_w"], qw[f"l{li}_n2_b"])
            ff1 = i_linear(xn2, qw[f"l{li}_ff1_w"], qw[f"l{li}_ff1_s"], qw[f"l{li}_ff1_b"], D_MODEL, D_FF)
            ff1 = [v if v > 0 else 0 for v in ff1]
            ff2 = i_linear(ff1, qw[f"l{li}_ff2_w"], qw[f"l{li}_ff2_s"], qw[f"l{li}_ff2_b"], D_FF, D_MODEL)
            h[t] = [h[t][j] + ff2[j] for j in range(D_MODEL)]

    logits = i_linear(h[own_slot], qw["pol_w"], qw["pol_s"], qw["pol_b"], D_MODEL, NUM_ACTIONS)
    eff_mask = list(amask)
    if sum(eff_mask) == 0:
        eff_mask[0] = 1
    return [logits[a] if eff_mask[a] != 0 else MASKED_LOGIT for a in range(NUM_ACTIONS)]


# ---- Float32 pure-Python reference for parity validation ----

def f_linear(x: list[float], w: list[float], b: list[float], in_dim: int, out_dim: int) -> list[float]:
    return [sum(x[i] * w[o * in_dim + i] for i in range(in_dim)) + b[o] for o in range(out_dim)]


def f_layernorm(x: list[float], w: list[float], b: list[float]) -> list[float]:
    d = len(x)
    m = sum(x) / d
    v = sum((u - m) ** 2 for u in x) / d
    inv = 1.0 / math.sqrt(v + 1e-5)
    return [(x[i] - m) * inv * w[i] + b[i] for i in range(d)]


def f_forward(ents: list[list[float]], mask: list[int], own_slot: int, amask: list[int], sd: dict) -> list[float]:
    n = len(ents)
    h = []
    for t in range(n):
        h1 = [max(0.0, v) for v in f_linear(ents[t], sd["enc.0.weight"][1], sd["enc.0.bias"][1], FEAT_DIM, D_MODEL)]
        h.append(f_linear(h1, sd["enc.2.weight"][1], sd["enc.2.bias"][1], D_MODEL, D_MODEL))
    valid_idx = [t for t in range(n) if mask[t] != 0 or t == 0]
    for li in range(2):
        xn = [f_layernorm(h[t], sd[f"transformer.layers.{li}.norm1.weight"][1], sd[f"transformer.layers.{li}.norm1.bias"][1]) for t in range(n)]
        qkv = [f_linear(xn[t], sd[f"transformer.layers.{li}.self_attn.in_proj_weight"][1], sd[f"transformer.layers.{li}.self_attn.in_proj_bias"][1], D_MODEL, 3 * D_MODEL) for t in range(n)]
        attn_cat = [[0.0] * D_MODEL for _ in range(n)]
        for head in range(N_HEAD):
            off = head * D_HEAD
            for qi in range(n):
                sc = [sum(qkv[qi][off + j] * qkv[ki][D_MODEL + off + j] for j in range(D_HEAD)) / 4.0 for ki in valid_idx]
                msc = max(sc)
                ex = [math.exp(s - msc) for s in sc]
                sex = sum(ex)
                for j in range(D_HEAD):
                    attn_cat[qi][off + j] = sum(ex[ik] * qkv[ki][2 * D_MODEL + off + j] for ik, ki in enumerate(valid_idx)) / sex
        for t in range(n):
            ao = f_linear(attn_cat[t], sd[f"transformer.layers.{li}.self_attn.out_proj.weight"][1], sd[f"transformer.layers.{li}.self_attn.out_proj.bias"][1], D_MODEL, D_MODEL)
            h[t] = [h[t][j] + ao[j] for j in range(D_MODEL)]
        for t in range(n):
            xn2 = f_layernorm(h[t], sd[f"transformer.layers.{li}.norm2.weight"][1], sd[f"transformer.layers.{li}.norm2.bias"][1])
            ff1 = [max(0.0, v) for v in f_linear(xn2, sd[f"transformer.layers.{li}.linear1.weight"][1], sd[f"transformer.layers.{li}.linear1.bias"][1], D_MODEL, D_FF)]
            ff2 = f_linear(ff1, sd[f"transformer.layers.{li}.linear2.weight"][1], sd[f"transformer.layers.{li}.linear2.bias"][1], D_FF, D_MODEL)
            h[t] = [h[t][j] + ff2[j] for j in range(D_MODEL)]
    logits = f_linear(h[own_slot], sd["policy_head.weight"][1], sd["policy_head.bias"][1], D_MODEL, NUM_ACTIONS)
    eff = list(amask)
    if sum(eff) == 0:
        eff[0] = 1
    return [logits[a] if eff[a] != 0 else -1e4 for a in range(NUM_ACTIONS)]


def fmt_arr(vals: list[int], per_line: int = 16) -> str:
    lines = []
    for i in range(0, len(vals), per_line):
        lines.append("    " + ", ".join(str(x) for x in vals[i : i + per_line]) + ",")
    return "\n".join(lines)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--weights", required=True)
    ap.add_argument("--out-rs", required=True)
    args = ap.parse_args()

    sd = load_pt_state_dict(args.weights, FROZEN_GEN4_SHA256)
    qw = {}
    mapping_w = [
        ("enc0", "enc.0.weight", "enc.0.bias"),
        ("enc2", "enc.2.weight", "enc.2.bias"),
        ("l0_qkv", "transformer.layers.0.self_attn.in_proj_weight", "transformer.layers.0.self_attn.in_proj_bias"),
        ("l0_out", "transformer.layers.0.self_attn.out_proj.weight", "transformer.layers.0.self_attn.out_proj.bias"),
        ("l0_ff1", "transformer.layers.0.linear1.weight", "transformer.layers.0.linear1.bias"),
        ("l0_ff2", "transformer.layers.0.linear2.weight", "transformer.layers.0.linear2.bias"),
        ("l1_qkv", "transformer.layers.1.self_attn.in_proj_weight", "transformer.layers.1.self_attn.in_proj_bias"),
        ("l1_out", "transformer.layers.1.self_attn.out_proj.weight", "transformer.layers.1.self_attn.out_proj.bias"),
        ("l1_ff1", "transformer.layers.1.linear1.weight", "transformer.layers.1.linear1.bias"),
        ("l1_ff2", "transformer.layers.1.linear2.weight", "transformer.layers.1.linear2.bias"),
        ("pol", "policy_head.weight", "policy_head.bias"),
    ]
    for name, wk, bk in mapping_w:
        w_i8, s_q16 = quantize_weight(sd[wk][1])
        qw[f"{name}_w"] = w_i8
        qw[f"{name}_s"] = s_q16
        qw[f"{name}_b"] = quantize_vec(sd[bk][1])
    for li in range(2):
        for nk in ("norm1", "norm2"):
            short = f"l{li}_n{nk[-1]}"
            qw[f"{short}_w"] = quantize_vec(sd[f"transformer.layers.{li}.{nk}.weight"][1])
            qw[f"{short}_b"] = quantize_vec(sd[f"transformer.layers.{li}.{nk}.bias"][1])

    rng = random.Random(1122)
    agree, max_err = 0, 0.0
    golden = []
    n_test = 40
    for k in range(n_test):
        n_ent = rng.randint(3, 10)
        ents_q16 = [[int(round(rng.uniform(-1.0, 1.0) * ONE)) for _ in range(FEAT_DIM)] for _ in range(n_ent)]
        ents_f = [[v / ONE for v in row] for row in ents_q16]
        mask = [1] * n_ent
        if n_ent > 4 and k % 2 == 1:
            mask[-1] = 0
        own_slot = rng.randint(0, n_ent - 2)
        amask = [1 if rng.random() > 0.35 else 0 for _ in range(NUM_ACTIONS)]
        amask[0] = 1

        fl = f_forward(ents_f, mask, own_slot, amask, sd)
        il = i_forward(ents_q16, mask, own_slot, amask, qw)
        for a in range(NUM_ACTIONS):
            if amask[a] != 0:
                max_err = max(max_err, abs(fl[a] - il[a] / ONE))
        if max(range(NUM_ACTIONS), key=lambda a: fl[a]) == max(range(NUM_ACTIONS), key=lambda a: il[a]):
            agree += 1
        if k < 4:
            golden.append((ents_q16, mask, own_slot, amask, il))

    print(f"Q16 integer vs FP32 parity ({n_test} states): argmax agree={agree}/{n_test}, max_logit_err={max_err:.4f}")
    assert agree >= int(0.95 * n_test), f"Parity too low: {agree}/{n_test}"

    out = []
    out.append("//! Quantized Q16 integer weights for the Gen 4 Entity-Attention Tactical Combat Transformer (#1122).")
    out.append("//!")
    out.append("//! Generated by `tools/sim/export_neural_tactics_weights.py` from frozen checkpoint")
    out.append(f"//! SHA-256 `{FROZEN_GEN4_SHA256}`.")
    out.append("#![allow(clippy::excessive_precision, clippy::unreadable_literal)]")
    out.append("")
    out.append(f"pub const TRAINED_RULES_VERSION: u32 = {TRAINED_RULES_VERSION};")
    out.append(f"pub const VERIFIED_RULES_VERSION: u32 = {VERIFIED_RULES_VERSION};")
    out.append(f'pub const WEIGHTS_SHA256: &str = "{FROZEN_GEN4_SHA256}";')
    out.append("")
    out.append(f"pub const EXP_LUT: [i32; 257] = [\n{fmt_arr(EXP_LUT)}\n];")
    out.append("")
    for name, _, _ in mapping_w:
        U = name.upper()
        w = qw[f"{name}_w"]
        b = qw[f"{name}_b"]
        s = qw[f"{name}_s"]
        out.append(f"pub const {U}_S: i32 = {s};")
        out.append(f"pub const {U}_W: [i8; {len(w)}] = [\n{fmt_arr(w, 24)}\n];")
        out.append(f"pub const {U}_B: [i32; {len(b)}] = [\n{fmt_arr(b, 16)}\n];")
        out.append("")
    for li in range(2):
        for nk in ("n1", "n2"):
            short = f"l{li}_{nk}"
            U = short.upper()
            w = qw[f"{short}_w"]
            b = qw[f"{short}_b"]
            out.append(f"pub const {U}_W: [i32; {len(w)}] = [\n{fmt_arr(w, 16)}\n];")
            out.append(f"pub const {U}_B: [i32; {len(b)}] = [\n{fmt_arr(b, 16)}\n];")
            out.append("")

    out.append("#[cfg(test)]")
    out.append("pub struct GoldenCase {")
    out.append("    pub ents: &'static [[i32; 24]],")
    out.append("    pub mask: &'static [u8],")
    out.append("    pub own_slot: usize,")
    out.append("    pub amask: [u8; 12],")
    out.append("    pub expected_logits: [i32; 12],")
    out.append("}")
    out.append("")
    for idx_g, (ents_q16, mask, own_slot, amask, il) in enumerate(golden):
        out.append("#[cfg(test)]")
        rows_s = ",\n".join("    [" + ", ".join(str(x) for x in r) + "]" for r in ents_q16)
        out.append(f"const GOLDEN_{idx_g}_ENTS: &[[i32; 24]] = &[\n{rows_s},\n];")
        out.append("#[cfg(test)]")
        out.append(f"const GOLDEN_{idx_g}_MASK: &[u8] = &[{', '.join(str(x) for x in mask)}];")
    out.append("#[cfg(test)]")
    out.append("pub const GOLDEN_CASES: &[GoldenCase] = &[")
    for idx_g, (_, _, own_slot, amask, il) in enumerate(golden):
        out.append("    GoldenCase {")
        out.append(f"        ents: GOLDEN_{idx_g}_ENTS,")
        out.append(f"        mask: GOLDEN_{idx_g}_MASK,")
        out.append(f"        own_slot: {own_slot},")
        out.append(f"        amask: [{', '.join(str(x) for x in amask)}],")
        out.append(f"        expected_logits: [{', '.join(str(x) for x in il)}],")
        out.append("    },")
    out.append("];")
    out.append("")

    with open(args.out_rs, "w") as f:
        f.write("\n".join(out))
    print(f"Wrote {args.out_rs} ({len(out)} lines)")


if __name__ == "__main__":
    main()
