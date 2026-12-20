"""Compact PyTorch multi-head policy + value network for Legatum BC/RL (Spike 3).

Locked observation and action schema (matching Spike 2 on #2309):
- Spatial observation: [B, 48, 32, 32] (float32, H=48, W=32, C=32; permuted to
  [B, 32, 48, 32] for Conv2d).
- Global observation: [B, 192] (float32).
- 5 masked behavior/value heads:
  1. Research:     [B, 50]      (TechId logits)
  2. City Economy: [B, 80]      (configurable macro build/buy action logits)
  3. Diplomacy:    [B, 7, 5]    (7 rivals x {noop, war, peace, alliance, accept})
  4. Unit Tactics: [B, 16]      (default macro stances/targets) or [B, 48*32]
                                when tactics_mode="spatial"
  5. Value:        [B]          (scalar win probability via sigmoid, or [-1, 1] via tanh)

The default configuration has ~666K parameters so INT8-quantized weights fit in
~0.7 MB (well within the ~1-3 MB budget for future Rust/WASM inference).
"""

from __future__ import annotations

import json
import struct
from dataclasses import asdict, dataclass
from pathlib import Path
from typing import Any, Dict, Optional, Tuple

try:
    import torch
    import torch.nn as nn
    import torch.nn.functional as F

    TORCH_AVAILABLE = True
except ImportError:  # pragma: no cover - exercised when torch is absent
    torch = None  # type: ignore[assignment]
    nn = None  # type: ignore[assignment]
    F = None  # type: ignore[assignment]
    TORCH_AVAILABLE = False

# Locked schema constants (Spike 2 & Spike 3, #2309)
SPATIAL_H = 48
SPATIAL_W = 32
SPATIAL_C = 32
GLOBAL_DIM = 192

NUM_TECHS = 50
DEFAULT_ECONOMY_ACTIONS = 80
NUM_RIVALS = 7
NUM_DIPLOMACY_ACTIONS = 5
DIPLOMACY_ACTIONS: Tuple[str, ...] = ("noop", "war", "peace", "alliance", "accept")
DEFAULT_TACTICS_ACTIONS = 16

QUANTIZED_WEIGHTS_MAGIC = b"LQW1"


@dataclass
class ModelConfig:
    """Hyperparameters for LegatumPolicyValueNet."""

    spatial_h: int = SPATIAL_H
    spatial_w: int = SPATIAL_W
    spatial_c: int = SPATIAL_C
    global_dim: int = GLOBAL_DIM

    num_techs: int = NUM_TECHS
    num_economy_actions: int = DEFAULT_ECONOMY_ACTIONS
    num_rivals: int = NUM_RIVALS
    num_diplomacy_actions: int = NUM_DIPLOMACY_ACTIONS
    num_tactics_actions: int = DEFAULT_TACTICS_ACTIONS
    tactics_mode: str = "macro"  # "macro" -> [B, num_tactics_actions], "spatial" -> [B, H*W]
    value_activation: str = "sigmoid"  # "sigmoid" -> [0, 1], "tanh" -> [-1, 1]

    # Trunk width tuned for ~666K total parameters (~0.7 MB INT8 quantized).
    trunk_channels: int = 80
    num_res_blocks: int = 4
    global_hidden: int = 128
    fusion_hidden: int = 192
    value_hidden: int = 64

    def validate(self) -> None:
        if self.tactics_mode not in ("macro", "spatial"):
            raise ValueError(f"Unsupported tactics_mode: {self.tactics_mode!r}")
        if self.value_activation not in ("sigmoid", "tanh"):
            raise ValueError(f"Unsupported value_activation: {self.value_activation!r}")
        if self.num_res_blocks < 1:
            raise ValueError("num_res_blocks must be >= 1")

    @property
    def tactics_out_dim(self) -> int:
        if self.tactics_mode == "spatial":
            return self.spatial_h * self.spatial_w
        return self.num_tactics_actions

    def to_dict(self) -> Dict[str, Any]:
        return asdict(self)

    @classmethod
    def from_dict(cls, data: Dict[str, Any]) -> "ModelConfig":
        return cls(**data)


def _require_torch() -> None:
    if not TORCH_AVAILABLE:
        raise ImportError(
            "PyTorch is required for LegatumPolicyValueNet. "
            "Install torch (e.g. `pip install torch`) or run on Google Colab."
        )


if TORCH_AVAILABLE:

    class ResidualBlock(nn.Module):
        """Lightweight 3x3 residual block with BatchNorm and SiLU."""

        def __init__(self, channels: int) -> None:
            super().__init__()
            self.conv1 = nn.Conv2d(channels, channels, kernel_size=3, padding=1, bias=False)
            self.bn1 = nn.BatchNorm2d(channels)
            self.conv2 = nn.Conv2d(channels, channels, kernel_size=3, padding=1, bias=False)
            self.bn2 = nn.BatchNorm2d(channels)
            self.act = nn.SiLU(inplace=True)

        def forward(self, x: torch.Tensor) -> torch.Tensor:
            residual = x
            out = self.act(self.bn1(self.conv1(x)))
            out = self.bn2(self.conv2(out))
            return self.act(out + residual)


    class LegatumPolicyValueNet(nn.Module):
        """Compact 4-block residual Conv2d + Global MLP multi-head network.

        Forward inputs:
            spatial: FloatTensor [B, 48, 32, 32] (NHWC layout from Rust C ABI)
            global_obs: FloatTensor [B, 192]

        Forward outputs (dict of tensors):
            research:    [B, num_techs]
            economy:     [B, num_economy_actions]
            diplomacy:   [B, num_rivals, num_diplomacy_actions]
            tactics:     [B, num_tactics_actions] or [B, H*W]
            value_logit: [B]
            value:       [B] (sigmoid or tanh of value_logit)
        """

        def __init__(self, config: Optional[ModelConfig] = None) -> None:
            super().__init__()
            self.config = config or ModelConfig()
            self.config.validate()
            c = self.config

            # Spatial trunk: [B, C_in, H, W] -> [B, trunk_channels, H, W]
            self.stem = nn.Sequential(
                nn.Conv2d(c.spatial_c, c.trunk_channels, kernel_size=3, padding=1, bias=False),
                nn.BatchNorm2d(c.trunk_channels),
                nn.SiLU(inplace=True),
            )
            self.res_blocks = nn.Sequential(
                *(ResidualBlock(c.trunk_channels) for _ in range(c.num_res_blocks))
            )

            # Global empire vector MLP: [B, 192] -> [B, global_hidden]
            self.global_mlp = nn.Sequential(
                nn.Linear(c.global_dim, c.global_hidden),
                nn.LayerNorm(c.global_hidden),
                nn.SiLU(inplace=True),
                nn.Linear(c.global_hidden, c.global_hidden),
                nn.LayerNorm(c.global_hidden),
                nn.SiLU(inplace=True),
            )

            # Fusion MLP: concat(avg_pool, max_pool, global_feat) -> [B, fusion_hidden]
            fusion_in = c.trunk_channels * 2 + c.global_hidden
            self.fusion_mlp = nn.Sequential(
                nn.Linear(fusion_in, c.fusion_hidden),
                nn.LayerNorm(c.fusion_hidden),
                nn.SiLU(inplace=True),
                nn.Linear(c.fusion_hidden, c.fusion_hidden),
                nn.LayerNorm(c.fusion_hidden),
                nn.SiLU(inplace=True),
            )

            # 5 behavior / value heads
            self.research_head = nn.Linear(c.fusion_hidden, c.num_techs)
            self.economy_head = nn.Linear(c.fusion_hidden, c.num_economy_actions)
            self.diplomacy_head = nn.Linear(
                c.fusion_hidden, c.num_rivals * c.num_diplomacy_actions
            )

            if c.tactics_mode == "spatial":
                # FiLM-style spatial pointer over [B, H*W]
                self.tactics_cond = nn.Linear(c.fusion_hidden, c.trunk_channels)
                self.tactics_conv = nn.Conv2d(c.trunk_channels, 1, kernel_size=1)
                self.tactics_head = None
            else:
                self.tactics_cond = None
                self.tactics_conv = None
                self.tactics_head = nn.Linear(c.fusion_hidden, c.num_tactics_actions)

            self.value_head = nn.Sequential(
                nn.Linear(c.fusion_hidden, c.value_hidden),
                nn.SiLU(inplace=True),
                nn.Linear(c.value_hidden, 1),
            )

        def count_parameters(self, trainable_only: bool = True) -> int:
            params = self.parameters()
            if trainable_only:
                return sum(p.numel() for p in params if p.requires_grad)
            return sum(p.numel() for p in params)

        def forward(
            self,
            spatial: torch.Tensor,
            global_obs: torch.Tensor,
        ) -> Dict[str, torch.Tensor]:
            c = self.config
            if spatial.ndim != 4:
                raise ValueError(f"Expected 4D spatial tensor [B, H, W, C], got {tuple(spatial.shape)}")
            if spatial.shape[1:] != (c.spatial_h, c.spatial_w, c.spatial_c):
                raise ValueError(
                    f"Expected spatial shape [B, {c.spatial_h}, {c.spatial_w}, {c.spatial_c}], "
                    f"got {tuple(spatial.shape)}"
                )
            if global_obs.ndim != 2 or global_obs.shape[1] != c.global_dim:
                raise ValueError(
                    f"Expected global_obs shape [B, {c.global_dim}], got {tuple(global_obs.shape)}"
                )

            # NHWC -> NCHW for Conv2d
            x = spatial.permute(0, 3, 1, 2).contiguous()
            feat_map = self.res_blocks(self.stem(x))  # [B, trunk_channels, H, W]

            avg_pool = feat_map.mean(dim=(2, 3))
            max_pool = feat_map.amax(dim=(2, 3))
            global_feat = self.global_mlp(global_obs)

            fused = self.fusion_mlp(torch.cat([avg_pool, max_pool, global_feat], dim=1))

            batch_size = fused.shape[0]
            research_logits = self.research_head(fused)
            economy_logits = self.economy_head(fused)
            diplomacy_logits = self.diplomacy_head(fused).view(
                batch_size, c.num_rivals, c.num_diplomacy_actions
            )

            if c.tactics_mode == "spatial":
                assert self.tactics_cond is not None and self.tactics_conv is not None
                cond = self.tactics_cond(fused).unsqueeze(-1).unsqueeze(-1)
                tactics_logits = self.tactics_conv(F.silu(feat_map + cond)).flatten(1)
            else:
                assert self.tactics_head is not None
                tactics_logits = self.tactics_head(fused)

            value_logit = self.value_head(fused).squeeze(-1)
            if c.value_activation == "tanh":
                value = torch.tanh(value_logit)
            else:
                value = torch.sigmoid(value_logit)

            return {
                "research": research_logits,
                "economy": economy_logits,
                "diplomacy": diplomacy_logits,
                "tactics": tactics_logits,
                "value_logit": value_logit,
                "value": value,
            }


def apply_action_mask(
    logits: "torch.Tensor",
    mask: "torch.Tensor",
    mask_value: float = -1e9,
) -> "torch.Tensor":
    """Mask illegal action logits in float32 for numerical stability under AMP."""
    _require_torch()
    logits_f32 = logits.float()
    legal = mask.to(dtype=torch.bool, device=logits.device)
    return logits_f32.masked_fill(~legal, mask_value)


def masked_cross_entropy(
    logits: "torch.Tensor",
    targets: "torch.Tensor",
    mask: "torch.Tensor",
    ignore_index: int = -1,
) -> "torch.Tensor":
    """Cross-entropy over legal actions only.

    Supports both 2D heads ``[B, A]`` with targets ``[B]`` and 3D multi-slot
    heads ``[B, R, A]`` (e.g. diplomacy ``[B, 7, 5]``) with targets ``[B, R]``.

    Rows where ``target == ignore_index``, where the mask has zero legal
    actions, or where the target itself is marked illegal are excluded so the
    loss never produces NaNs.
    """
    _require_torch()
    num_actions = logits.shape[-1]
    flat_logits = logits.reshape(-1, num_actions)
    flat_mask = mask.reshape(-1, num_actions).to(dtype=torch.bool, device=logits.device)
    flat_targets = targets.reshape(-1).to(dtype=torch.long, device=logits.device)

    has_legal = flat_mask.any(dim=-1)
    valid = (flat_targets != ignore_index) & has_legal
    # Guard against out-of-range targets before checking target legality
    in_range = (flat_targets >= 0) & (flat_targets < num_actions)
    valid = valid & in_range

    if valid.any():
        safe_targets = flat_targets[valid]
        sel_mask = flat_mask[valid]
        target_is_legal = sel_mask.gather(1, safe_targets.unsqueeze(1)).squeeze(1)
        valid_indices = valid.nonzero(as_tuple=False).squeeze(-1)[target_is_legal]
    else:
        valid_indices = torch.empty(0, dtype=torch.long, device=logits.device)

    if valid_indices.numel() == 0:
        # Preserve autograd graph with zero contribution
        return flat_logits.sum() * 0.0

    masked = apply_action_mask(flat_logits[valid_indices], flat_mask[valid_indices])
    log_probs = F.log_softmax(masked, dim=-1)
    nll = -log_probs.gather(1, flat_targets[valid_indices].unsqueeze(1)).squeeze(1)
    return nll.mean()


def masked_top1_accuracy(
    logits: "torch.Tensor",
    targets: "torch.Tensor",
    mask: "torch.Tensor",
    ignore_index: int = -1,
) -> Tuple[int, int]:
    """Return ``(correct_count, valid_count)`` over legal actions."""
    _require_torch()
    num_actions = logits.shape[-1]
    flat_logits = logits.reshape(-1, num_actions)
    flat_mask = mask.reshape(-1, num_actions).to(dtype=torch.bool, device=logits.device)
    flat_targets = targets.reshape(-1).to(dtype=torch.long, device=logits.device)

    valid = (
        (flat_targets != ignore_index)
        & (flat_targets >= 0)
        & (flat_targets < num_actions)
        & flat_mask.any(dim=-1)
    )
    if not valid.any():
        return 0, 0

    masked = apply_action_mask(flat_logits[valid], flat_mask[valid])
    preds = masked.argmax(dim=-1)
    correct = int((preds == flat_targets[valid]).sum().item())
    total = int(valid.sum().item())
    return correct, total


def export_quantized_weights(
    model: "LegatumPolicyValueNet",
    output_path: str | Path,
) -> Dict[str, Any]:
    """Export per-tensor symmetric INT8 weights for future Rust/WASM inference.

    Binary format (`LQW1`):
      - 4 bytes magic: ``b"LQW1"``
      - 4 bytes uint32 LE: JSON manifest byte length
      - UTF-8 JSON manifest with ``config`` and ``tensors`` metadata
      - Concatenated raw little-endian tensor bytes:
        - 2D/4D weight tensors quantized to ``int8`` with ``scale = max(|w|) / 127``
        - 1D bias / LayerNorm / BatchNorm tensors stored as ``float32``
    """
    _require_torch()
    out_path = Path(output_path)
    out_path.parent.mkdir(parents=True, exist_ok=True)

    state = model.state_dict()
    manifest_tensors = []
    blobs = []
    offset = 0
    total_params = 0
    fp32_bytes = 0

    for name, tensor in state.items():
        if name.endswith("num_batches_tracked"):
            continue
        t = tensor.detach().cpu().contiguous().to(torch.float32)
        numel = t.numel()
        total_params += numel
        fp32_bytes += numel * 4

        if t.ndim >= 2 and name.endswith("weight"):
            max_abs = float(t.abs().max().item())
            scale = max_abs / 127.0 if max_abs > 0.0 else 1.0
            q = torch.clamp(torch.round(t / scale), -127, 127).to(torch.int8)
            try:
                raw = q.numpy().tobytes()
            except RuntimeError:
                raw = struct.pack(f"<{numel}b", *q.flatten().tolist())
            dtype_str = "int8"
        else:
            scale = 1.0
            try:
                raw = t.numpy().astype("<f4", copy=False).tobytes()
            except RuntimeError:
                raw = struct.pack(f"<{numel}f", *t.flatten().tolist())
            dtype_str = "float32"

        manifest_tensors.append(
            {
                "name": name,
                "shape": list(t.shape),
                "dtype": dtype_str,
                "scale": scale,
                "offset": offset,
                "nbytes": len(raw),
            }
        )
        blobs.append(raw)
        offset += len(raw)

    manifest = {
        "format": "LQW1",
        "config": model.config.to_dict(),
        "tensors": manifest_tensors,
    }
    manifest_bytes = json.dumps(manifest, separators=(",", ":")).encode("utf-8")

    with out_path.open("wb") as f:
        f.write(QUANTIZED_WEIGHTS_MAGIC)
        f.write(struct.pack("<I", len(manifest_bytes)))
        f.write(manifest_bytes)
        for blob in blobs:
            f.write(blob)

    quantized_bytes = out_path.stat().st_size
    return {
        "output_path": str(out_path),
        "total_params": total_params,
        "fp32_bytes": fp32_bytes,
        "quantized_bytes": quantized_bytes,
        "compression_ratio": round(fp32_bytes / max(quantized_bytes, 1), 2),
    }
