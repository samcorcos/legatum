"""Compact PyTorch multi-head policy + value network for Legatum BC/RL (Spike 3).

Versioned observation & action contract (SCHEMA_VERSION = 2), matching
`crates/rl/src/encoder.rs` and `crates/rl/src/action.rs` (PR #2314) 100% byte-for-byte:
- Spatial observation: [B, 32, 48, 32] (float32, row-major NHWC with MAP_HEIGHT=32,
  MAP_WIDTH=48, C=32 matching `Map::index = row * width + col`; permuted to
  [B, 32, 32, 48] NCHW for Conv2d).
- Global observation:  [B, 192] (float32).
- 4 masked policy heads + 1 value head:
  1. Research:     [B, 50]      (TechId logits; -1 when no tech is legal)
  2. City Economy: [B, 16, 8]   (16 city slots x 8 macro choices)
  3. Diplomacy:    [B, 7, 4]    (7 rival slots x {noop, declare_war, propose_peace, accept_proposal})
  4. Unit Tactics: [B, 32, 10]  (32 unit slots x {skip, dir_0..5, ranged_attack, found_city, sleep})
  5. Value:        [B]          (scalar win probability via sigmoid, or [-1, 1] via tanh)
- Flat C-ABI action vector per player (`ACTION_DIM = 56`, `int32`):
  `[research (1), cities (16), diplomacy (7), units (32)]`.

Default configuration has ~734K parameters so INT8-quantized weights fit in
~0.75 MB (well within the ~1-3 MB budget for future Rust/WASM inference).
"""

from __future__ import annotations

import json
import struct
from dataclasses import asdict, dataclass
from pathlib import Path
from typing import Any, Dict, List, Optional, Sequence, Tuple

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

# Versioned schema constants matching crates/rl/src/{encoder,action}.rs (PR #2314)
SCHEMA_VERSION = 2

MAP_HEIGHT = 32  # MAX_HEIGHT in encoder.rs (row axis y in 0..32)
MAP_WIDTH = 48  # MAX_WIDTH in encoder.rs (col axis x in 0..48; tile_idx = y * 48 + x)
SPATIAL_C = 32  # SPATIAL_CHANNELS in encoder.rs
GLOBAL_DIM = 192  # GLOBAL_LEN in encoder.rs
GLOBAL_TURN_INDEX = 14
GLOBAL_RESEARCH_MASK_START = 83
GLOBAL_RESEARCH_MASK_END = 133

RESEARCH_ACTIONS = 50
MAX_CITIES = 16
CITY_ACTIONS = 8
CITY_ACTION_NAMES: Tuple[str, ...] = (
    "noop",
    "melee_mounted",
    "ranged",
    "settler",
    "scout",
    "building",
    "project",
    "gold_buy",
)

MAX_RIVALS = 7
DIPLO_ACTIONS = 4
DIPLO_ACTION_NAMES: Tuple[str, ...] = (
    "noop",
    "declare_war",
    "propose_peace",
    "accept_proposal",
)

MAX_UNITS = 32
UNIT_ACTIONS = 10
UNIT_ACTION_NAMES: Tuple[str, ...] = (
    "skip",
    "dir_0",
    "dir_1",
    "dir_2",
    "dir_3",
    "dir_4",
    "dir_5",
    "ranged_attack",
    "found_city",
    "sleep",
)

ACTION_DIM = 1 + MAX_CITIES + MAX_RIVALS + MAX_UNITS  # 56

QUANTIZED_WEIGHTS_MAGIC = b"LQW2"


@dataclass
class ModelConfig:
    """Hyperparameters for LegatumPolicyValueNet (SCHEMA_VERSION = 2)."""

    schema_version: int = SCHEMA_VERSION
    map_height: int = MAP_HEIGHT
    map_width: int = MAP_WIDTH
    spatial_c: int = SPATIAL_C
    global_dim: int = GLOBAL_DIM

    research_actions: int = RESEARCH_ACTIONS
    max_cities: int = MAX_CITIES
    city_actions: int = CITY_ACTIONS
    max_rivals: int = MAX_RIVALS
    diplo_actions: int = DIPLO_ACTIONS
    max_units: int = MAX_UNITS
    unit_actions: int = UNIT_ACTIONS

    value_activation: str = "sigmoid"  # "sigmoid" -> [0, 1], "tanh" -> [-1, 1]

    # Trunk width tuned for ~734K total parameters (~0.75 MB INT8 quantized).
    trunk_channels: int = 80
    num_res_blocks: int = 4
    global_hidden: int = 128
    fusion_hidden: int = 192
    value_hidden: int = 64
    entity_aligned: bool = False

    def validate(self) -> None:
        if self.schema_version != SCHEMA_VERSION:
            raise ValueError(
                f"Unsupported schema_version {self.schema_version}; expected {SCHEMA_VERSION}"
            )
        if (
            self.map_height != MAP_HEIGHT
            or self.map_width != MAP_WIDTH
            or self.spatial_c != SPATIAL_C
            or self.global_dim != GLOBAL_DIM
        ):
            raise ValueError("Observation dimensions must match crates/rl/src/encoder.rs contract")
        if self.value_activation not in ("sigmoid", "tanh"):
            raise ValueError(f"Unsupported value_activation: {self.value_activation!r}")
        if self.num_res_blocks < 1:
            raise ValueError("num_res_blocks must be >= 1")
        if (
            self.research_actions != RESEARCH_ACTIONS
            or self.max_cities != MAX_CITIES
            or self.city_actions != CITY_ACTIONS
            or self.max_rivals != MAX_RIVALS
            or self.diplo_actions != DIPLO_ACTIONS
            or self.max_units != MAX_UNITS
            or self.unit_actions != UNIT_ACTIONS
        ):
            raise ValueError("Action dimensions must match crates/rl/src/action.rs contract")

    @property
    def action_dim(self) -> int:
        return 1 + self.max_cities + self.max_rivals + self.max_units

    def to_dict(self) -> Dict[str, Any]:
        return asdict(self)

    @classmethod
    def from_dict(cls, data: Dict[str, Any]) -> "ModelConfig":
        return cls(**data)


def pack_flat_actions(
    research: Sequence[int],
    economy: Sequence[Sequence[int]],
    diplomacy: Sequence[Sequence[int]],
    tactics: Sequence[Sequence[int]],
) -> List[List[int]]:
    """Pack per-head discrete choices into flat `ACTION_DIM = 56` rows.

    Matches `PlayerAction::write_to_slice` in `crates/rl/src/action.rs`:
      `[research, cities[0..16], diplomacy[0..7], units[0..32]]`.
    """
    batch = len(research)
    if len(economy) != batch or len(diplomacy) != batch or len(tactics) != batch:
        raise ValueError("All action heads must have the same batch length")

    rows: List[List[int]] = []
    for i in range(batch):
        cities = list(economy[i])
        diplo = list(diplomacy[i])
        units = list(tactics[i])
        if len(cities) != MAX_CITIES:
            raise ValueError(f"Expected {MAX_CITIES} city actions, got {len(cities)}")
        if len(diplo) != MAX_RIVALS:
            raise ValueError(f"Expected {MAX_RIVALS} diplomacy actions, got {len(diplo)}")
        if len(units) != MAX_UNITS:
            raise ValueError(f"Expected {MAX_UNITS} unit actions, got {len(units)}")
        rows.append([int(research[i]), *(int(x) for x in cities), *(int(x) for x in diplo), *(int(x) for x in units)])
    return rows


def reshape_flat_spatial_to_hwc(
    flat: Sequence[float],
    map_height: int = MAP_HEIGHT,
    map_width: int = MAP_WIDTH,
    channels: int = SPATIAL_C,
) -> List[List[List[float]]]:
    """Reshape one flat Rust spatial buffer `(y * map_width + x) * channels + ch` into `[H, W, C]`."""
    expected = map_height * map_width * channels
    if len(flat) != expected:
        raise ValueError(f"Expected flat spatial length {expected}, got {len(flat)}")
    row_stride = map_width * channels
    return [
        [
            list(flat[h * row_stride + w * channels : h * row_stride + (w + 1) * channels])
            for w in range(map_width)
        ]
        for h in range(map_height)
    ]


def hwc_to_chw(hwc: Sequence[Sequence[Sequence[float]]]) -> List[List[List[float]]]:
    """Permute `[H, W, C]` into Conv2d `[C, H, W]` without changing row/col coordinates."""
    h_dim = len(hwc)
    w_dim = len(hwc[0]) if h_dim else 0
    c_dim = len(hwc[0][0]) if w_dim else 0
    return [
        [[float(hwc[h][w][c]) for w in range(w_dim)] for h in range(h_dim)]
        for c in range(c_dim)
    ]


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
            spatial:    FloatTensor [B, 32, 48, 32] (row-major NHWC: H=32, W=48, C=32)
            global_obs: FloatTensor [B, 192]

        Forward outputs (dict of tensors):
            research:    [B, 50]
            economy:     [B, 16, 8]
            diplomacy:   [B, 7, 4]
            tactics:     [B, 32, 10]
            value_logit: [B]
            value:       [B] (sigmoid or tanh of value_logit)
        """

        def __init__(self, config: Optional[ModelConfig] = None) -> None:
            super().__init__()
            self.config = config or ModelConfig()
            self.config.validate()
            c = self.config

            self.stem = nn.Sequential(
                nn.Conv2d(c.spatial_c, c.trunk_channels, kernel_size=3, padding=1, bias=False),
                nn.BatchNorm2d(c.trunk_channels),
                nn.SiLU(inplace=True),
            )
            self.res_blocks = nn.Sequential(
                *(ResidualBlock(c.trunk_channels) for _ in range(c.num_res_blocks))
            )

            self.global_mlp = nn.Sequential(
                nn.Linear(c.global_dim, c.global_hidden),
                nn.LayerNorm(c.global_hidden),
                nn.SiLU(inplace=True),
                nn.Linear(c.global_hidden, c.global_hidden),
                nn.LayerNorm(c.global_hidden),
                nn.SiLU(inplace=True),
            )

            fusion_in = c.trunk_channels * 2 + c.global_hidden
            self.fusion_mlp = nn.Sequential(
                nn.Linear(fusion_in, c.fusion_hidden),
                nn.LayerNorm(c.fusion_hidden),
                nn.SiLU(inplace=True),
                nn.Linear(c.fusion_hidden, c.fusion_hidden),
                nn.LayerNorm(c.fusion_hidden),
                nn.SiLU(inplace=True),
            )

            self.research_head = nn.Linear(c.fusion_hidden, c.research_actions)
            self.diplomacy_head = nn.Linear(c.fusion_hidden, c.max_rivals * c.diplo_actions)
            if c.entity_aligned:
                entity_in = c.trunk_channels + c.fusion_hidden
                self.city_entity_head = nn.Sequential(
                    nn.Linear(entity_in, 128),
                    nn.SiLU(inplace=True),
                    nn.Linear(128, c.city_actions),
                )
                self.unit_entity_head = nn.Sequential(
                    nn.Linear(entity_in, 128),
                    nn.SiLU(inplace=True),
                    nn.Linear(128, c.unit_actions),
                )
            else:
                self.economy_head = nn.Linear(c.fusion_hidden, c.max_cities * c.city_actions)
                self.tactics_head = nn.Linear(c.fusion_hidden, c.max_units * c.unit_actions)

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

        def _gather_entity_features(
            self,
            feat_map: torch.Tensor,
            tiles: Optional[torch.Tensor],
            num_slots: int,
        ) -> torch.Tensor:
            """Gather local Conv2d features `[B, num_slots, C]` at each entity's flat tile index."""
            B, C, H, W = feat_map.shape
            if tiles is None:
                return torch.zeros((B, num_slots, C), dtype=feat_map.dtype, device=feat_map.device)
            feat_flat = feat_map.permute(0, 2, 3, 1).reshape(B, H * W, C)
            valid = (tiles >= 0) & (tiles < H * W)
            safe_idx = tiles.clamp(0, H * W - 1).long().unsqueeze(-1).expand(-1, -1, C)
            gathered = feat_flat.gather(1, safe_idx)
            return torch.where(valid.unsqueeze(-1), gathered, torch.zeros_like(gathered))

        def forward(
            self,
            spatial: torch.Tensor,
            global_obs: torch.Tensor,
            city_tiles: Optional[torch.Tensor] = None,
            unit_tiles: Optional[torch.Tensor] = None,
        ) -> Dict[str, torch.Tensor]:
            c = self.config
            if spatial.ndim != 4:
                raise ValueError(
                    f"Expected 4D spatial tensor [B, H, W, C], got {tuple(spatial.shape)}"
                )
            if spatial.shape[1:] != (c.map_height, c.map_width, c.spatial_c):
                raise ValueError(
                    f"Expected spatial shape [B, {c.map_height}, {c.map_width}, {c.spatial_c}], "
                    f"got {tuple(spatial.shape)}"
                )
            if global_obs.ndim != 2 or global_obs.shape[1] != c.global_dim:
                raise ValueError(
                    f"Expected global_obs shape [B, {c.global_dim}], got {tuple(global_obs.shape)}"
                )

            # [B, H=32, W=48, C=32] -> [B, C=32, H=32, W=48] for Conv2d
            x = spatial.permute(0, 3, 1, 2).contiguous()
            feat_map = self.res_blocks(self.stem(x))

            avg_pool = feat_map.mean(dim=(2, 3))
            max_pool = feat_map.amax(dim=(2, 3))
            global_feat = self.global_mlp(global_obs)

            fused = self.fusion_mlp(torch.cat([avg_pool, max_pool, global_feat], dim=1))

            batch_size = fused.shape[0]
            research_logits = self.research_head(fused)
            diplomacy_logits = self.diplomacy_head(fused).view(batch_size, c.max_rivals, c.diplo_actions)
            if c.entity_aligned:
                city_local = self._gather_entity_features(feat_map, city_tiles, c.max_cities)
                city_in = torch.cat(
                    [city_local, fused.unsqueeze(1).expand(-1, c.max_cities, -1)], dim=-1
                )
                economy_logits = self.city_entity_head(city_in)

                unit_local = self._gather_entity_features(feat_map, unit_tiles, c.max_units)
                unit_in = torch.cat(
                    [unit_local, fused.unsqueeze(1).expand(-1, c.max_units, -1)], dim=-1
                )
                tactics_logits = self.unit_entity_head(unit_in)
            else:
                economy_logits = self.economy_head(fused).view(batch_size, c.max_cities, c.city_actions)
                tactics_logits = self.tactics_head(fused).view(batch_size, c.max_units, c.unit_actions)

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


def select_masked_flat_actions(
    outputs: Dict[str, "torch.Tensor"],
    mask_research: "torch.Tensor",
    mask_economy: "torch.Tensor",
    mask_diplomacy: "torch.Tensor",
    mask_tactics: "torch.Tensor",
) -> "torch.Tensor":
    """Select greedy legal actions and pack directly into `[B, 56]` int32 for `LegatumVecEnv.step`."""
    _require_torch()
    res_mask = mask_research.to(dtype=torch.bool, device=outputs["research"].device)
    res_act = apply_action_mask(outputs["research"], res_mask).argmax(dim=-1).to(torch.int32)
    res_act = torch.where(res_mask.any(dim=-1), res_act, torch.full_like(res_act, -1))

    eco_mask = mask_economy.to(dtype=torch.bool, device=outputs["economy"].device)
    eco_act = apply_action_mask(outputs["economy"], eco_mask).argmax(dim=-1).to(torch.int32)
    eco_act = torch.where(eco_mask.any(dim=-1), eco_act, torch.zeros_like(eco_act))

    dip_mask = mask_diplomacy.to(dtype=torch.bool, device=outputs["diplomacy"].device)
    dip_act = apply_action_mask(outputs["diplomacy"], dip_mask).argmax(dim=-1).to(torch.int32)
    dip_act = torch.where(dip_mask.any(dim=-1), dip_act, torch.zeros_like(dip_act))

    tac_mask = mask_tactics.to(dtype=torch.bool, device=outputs["tactics"].device)
    tac_act = apply_action_mask(outputs["tactics"], tac_mask).argmax(dim=-1).to(torch.int32)
    tac_act = torch.where(tac_mask.any(dim=-1), tac_act, torch.zeros_like(tac_act))

    return torch.cat([res_act.unsqueeze(-1), eco_act, dip_act, tac_act], dim=-1).contiguous()


def masked_cross_entropy(
    logits: "torch.Tensor",
    targets: "torch.Tensor",
    mask: "torch.Tensor",
    ignore_index: int = -1,
) -> "torch.Tensor":
    """Cross-entropy over legal actions only.

    Supports both 2D heads ``[B, A]`` (research) with targets ``[B]`` and 3D
    multi-slot heads ``[B, S, A]`` (economy `[B, 16, 8]`, diplomacy `[B, 7, 4]`,
    tactics `[B, 32, 10]`) with targets ``[B, S]``.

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
    in_range = (flat_targets >= 0) & (flat_targets < num_actions)
    valid = (flat_targets != ignore_index) & has_legal & in_range

    if valid.any():
        safe_targets = flat_targets[valid]
        sel_mask = flat_mask[valid]
        target_is_legal = sel_mask.gather(1, safe_targets.unsqueeze(1)).squeeze(1)
        valid_indices = valid.nonzero(as_tuple=False).squeeze(-1)[target_is_legal]
    else:
        valid_indices = torch.empty(0, dtype=torch.long, device=logits.device)

    if valid_indices.numel() == 0:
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

    Binary format (`LQW2`):
      - 4 bytes magic: ``b"LQW2"``
      - 4 bytes uint32 LE: JSON manifest byte length
      - UTF-8 JSON manifest with ``schema_version``, ``config``, and ``tensors`` metadata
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
        "format": "LQW2",
        "schema_version": SCHEMA_VERSION,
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
