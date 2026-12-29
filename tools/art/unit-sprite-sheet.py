#!/usr/bin/env python3
"""Deterministic video-to-spritesheet processor for Legatum 2D animated units.

Implements the `legatum-sprites` post-processing specification:
  - `reframe`: composite a keyed unit miniature onto 960x960 #FF00FF at 58% height, feet at 82%.
  - `report`: inspect a raw #FF00FF clip (seam scores, residual magenta pixels, active span).
  - `build`: convert raw #FF00FF clips into foot-anchored, despilled atlases + `<slug>-anim.json`.

Requires `ffmpeg`, `ffprobe`, Pillow, and numpy.
"""
from __future__ import annotations

import argparse
import json
import math
import os
import subprocess
import sys
from dataclasses import dataclass
from fractions import Fraction
from typing import Dict, Iterable, List, Optional, Sequence, Tuple

import numpy as np
from PIL import Image, ImageEnhance

KEY_RGB = (255, 0, 255)
WORK_SIZE = 960
SCORE_SIZE = 120

ARCHETYPE_MOVE_WINDOWS: Dict[str, Tuple[int, int]] = {
    "infantry": (12, 34),
    "cavalry": (16, 44),
    "artillery": (16, 44),
}
IDLE_WINDOW: Tuple[int, int] = (24, 66)


@dataclass
class ClipInfo:
    width: int
    height: int
    fps: float


@dataclass
class LoopMatch:
    start: int
    period: int
    score: float
    base_motion: float
    fps: float
    indices: List[int]


@dataclass
class AttackSpan:
    start: int
    end: int
    peak_src: int
    contact_frame: int
    fps: float
    indices: List[int]


def probe_video(path: str) -> ClipInfo:
    cmd = [
        "ffprobe",
        "-v",
        "error",
        "-select_streams",
        "v:0",
        "-show_entries",
        "stream=width,height,r_frame_rate",
        "-of",
        "json",
        path,
    ]
    out = subprocess.check_output(cmd, text=True)
    stream = json.loads(out)["streams"][0]
    fps = float(Fraction(stream["r_frame_rate"]))
    return ClipInfo(width=int(stream["width"]), height=int(stream["height"]), fps=fps)


def decode_video(path: str, work_size: int = WORK_SIZE) -> Tuple[List[np.ndarray], ClipInfo]:
    """Decode all RGB frames with ffmpeg, bottom-align pad to square #FF00FF, resize to work_size."""
    info = probe_video(path)
    cmd = [
        "ffmpeg",
        "-v",
        "error",
        "-i",
        path,
        "-f",
        "rawvideo",
        "-pix_fmt",
        "rgb24",
        "-",
    ]
    raw = subprocess.check_output(cmd)
    frame_bytes = info.width * info.height * 3
    if frame_bytes <= 0 or len(raw) < frame_bytes:
        raise ValueError(f"Decoded zero frames from {path}")
    count = len(raw) // frame_bytes
    arr = np.frombuffer(raw[: count * frame_bytes], dtype=np.uint8).reshape(
        (count, info.height, info.width, 3)
    )
    # Decide landscape center-crop vs full-width pad once per clip so a single frame with
    # an arrow or muzzle puff in the side wings never shrinks mid-cycle relative to neighbors.
    force_pad: Optional[bool] = None
    if info.width > info.height:
        x0 = (info.width - info.height) // 2
        force_pad = any(_wings_have_content(arr[i], x0, info.height) for i in range(count))
    frames: List[np.ndarray] = []
    for i in range(count):
        frames.append(square_pad_and_resize_rgb(arr[i], work_size=work_size, force_pad=force_pad))
    return frames, info


def _wings_have_content(rgb: np.ndarray, x0: int, h: int) -> bool:
    left_wing = rgb[:, :x0]
    right_wing = rgb[:, x0 + h :]
    wings = np.concatenate([left_wing, right_wing], axis=1).astype(np.int16)
    non_mag = np.count_nonzero((np.minimum(wings[..., 0], wings[..., 2]) - wings[..., 1]) < 45)
    return bool(non_mag >= 32)


def square_pad_and_resize_rgb(
    rgb: np.ndarray, work_size: int = WORK_SIZE, force_pad: Optional[bool] = None
) -> np.ndarray:
    """Convert non-square RGB frame to square work_size x work_size without shrinking wide magenta-padded clips."""
    h, w, _ = rgb.shape
    if w > h:
        # Wide landscape (e.g. 1280x720 from Gemini Omni): center-crop to h x h if side wings are magenta.
        x0 = (w - h) // 2
        pad_wide = _wings_have_content(rgb, x0, h) if force_pad is None else force_pad
        if not pad_wide:
            rgb = rgb[:, x0 : x0 + h]
        else:
            side = w
            canvas = np.empty((side, side, 3), dtype=np.uint8)
            canvas[:, :] = KEY_RGB
            canvas[side - h :, :] = rgb
            rgb = canvas
    elif h > w:
        side = h
        canvas = np.empty((side, side, 3), dtype=np.uint8)
        canvas[:, :] = KEY_RGB
        x0 = (side - w) // 2
        canvas[:, x0 : x0 + w] = rgb
        rgb = canvas
    if rgb.shape[0] != work_size:
        im = Image.fromarray(rgb, mode="RGB").resize((work_size, work_size), Image.LANCZOS)
        return np.asarray(im, dtype=np.uint8)
    return rgb.copy()


def chroma_key_despill(
    rgb: np.ndarray,
    magenta_thresh: float = 0.18,
    sat_thresh: float = 0.28,
    rb_diff_max: float = 0.45,
    despill_strength: float = 0.6,
) -> np.ndarray:
    """Chroma-key #FF00FF (and muted purple ground shadows) and despill kept pixels."""
    f = rgb.astype(np.float32) / 255.0
    r, g, b = f[..., 0], f[..., 1], f[..., 2]
    cmax = np.maximum(np.maximum(r, g), b)
    cmin = np.minimum(np.minimum(r, g), b)
    sat = (cmax - cmin) / (cmax + 1e-6)
    magenta = np.minimum(r, b) - g

    # Soft transition band so anti-aliased edges stay smooth rather than jagged.
    soft_lo = magenta_thresh * 0.65
    bg_like = (sat > sat_thresh) & (np.abs(r - b) < rb_diff_max)
    hard_bg = bg_like & (magenta > magenta_thresh)
    edge_bg = bg_like & (magenta > soft_lo) & (~hard_bg)

    alpha = np.ones_like(r, dtype=np.float32)
    alpha[hard_bg] = 0.0
    if np.any(edge_bg):
        t = (magenta[edge_bg] - soft_lo) / max(1e-6, magenta_thresh - soft_lo)
        alpha[edge_bg] = np.clip(1.0 - t, 0.0, 1.0)

    # Full despill on semi-transparent edge pixels and pixels within 2px of transparency
    # so JPEG/H.264 chroma-subsampled magenta halos never survive as pink rims.
    solid = alpha >= 0.98
    near_edge = ~solid
    if np.any(~solid):
        p = np.pad(solid, 2, mode="constant", constant_values=False)
        eroded = (
            p[2:-2, 2:-2]
            & p[1:-3, 2:-2]
            & p[3:-1, 2:-2]
            & p[2:-2, 1:-3]
            & p[2:-2, 3:-1]
            & p[0:-4, 2:-2]
            & p[4:, 2:-2]
            & p[2:-2, 0:-4]
            & p[2:-2, 4:]
        )
        near_edge = ~eroded

    eff_despill = np.where(near_edge, 1.0, despill_strength).astype(np.float32)
    spill = np.maximum(0.0, magenta) * eff_despill
    r_out = np.clip(r - spill, 0.0, 1.0)
    b_out = np.clip(b - spill, 0.0, 1.0)
    g_out = g

    rgba = np.empty((rgb.shape[0], rgb.shape[1], 4), dtype=np.uint8)
    rgba[..., 0] = np.round(r_out * 255.0).astype(np.uint8)
    rgba[..., 1] = np.round(g_out * 255.0).astype(np.uint8)
    rgba[..., 2] = np.round(b_out * 255.0).astype(np.uint8)
    rgba[..., 3] = np.round(alpha * 255.0).astype(np.uint8)
    # Zero RGB on fully transparent pixels for cleaner compression & premultiplication.
    transparent = rgba[..., 3] == 0
    rgba[transparent, :3] = 0
    return rgba


def count_residual_magenta(rgba: np.ndarray, alpha_min: int = 16, delta: int = 8) -> int:
    """Count opaque pixels that still lean magenta (R > G + delta and B > G + delta)."""
    r = rgba[..., 0].astype(np.int16)
    g = rgba[..., 1].astype(np.int16)
    b = rgba[..., 2].astype(np.int16)
    a = rgba[..., 3]
    mask = (a >= alpha_min) & (r > g + delta) & (b > g + delta)
    return int(np.count_nonzero(mask))


def check_key_conflict(rgba: np.ndarray, magenta_thresh: float = 0.18) -> float:
    """Return fraction of opaque pixels in a keyed still that would trip the magenta key."""
    a = rgba[..., 3] >= 16
    total = int(np.count_nonzero(a))
    if total == 0:
        return 0.0
    f = rgba[..., :3].astype(np.float32) / 255.0
    r, g, b = f[..., 0], f[..., 1], f[..., 2]
    cmax = np.maximum(np.maximum(r, g), b)
    cmin = np.minimum(np.minimum(r, g), b)
    sat = (cmax - cmin) / (cmax + 1e-6)
    magenta = np.minimum(r, b) - g
    tripped = a & (magenta > magenta_thresh) & (sat > 0.28) & (np.abs(r - b) < 0.45)
    return float(np.count_nonzero(tripped)) / float(total)


def premultiply_resize(rgba: np.ndarray, size: Tuple[int, int], resample: int = Image.BOX) -> np.ndarray:
    """Premultiply RGB by alpha before resizing and un-premultiply afterward to prevent rim bleed."""
    f = rgba.astype(np.float32)
    a = f[..., 3:4] / 255.0
    pm = np.empty_like(f)
    pm[..., :3] = f[..., :3] * a
    pm[..., 3:4] = f[..., 3:4]
    pm_u8 = np.clip(np.round(pm), 0, 255).astype(np.uint8)
    resized = np.asarray(Image.fromarray(pm_u8, mode="RGBA").resize(size, resample), dtype=np.float32)
    ra = resized[..., 3:4] / 255.0
    out = np.zeros_like(resized)
    nz = ra[..., 0] > (1.0 / 510.0)
    out[nz, :3] = np.clip(resized[nz, :3] / ra[nz], 0.0, 255.0)
    out[..., 3] = resized[..., 3]
    return np.clip(np.round(out), 0, 255).astype(np.uint8)


def _score_thumb(rgba: np.ndarray) -> Tuple[np.ndarray, np.ndarray]:
    """Return premultiplied RGB float32 [0..255] and alpha float32 [0..1] at SCORE_SIZE."""
    small = premultiply_resize(rgba, (SCORE_SIZE, SCORE_SIZE), Image.BOX).astype(np.float32)
    a = small[..., 3] / 255.0
    rgb_pm = small[..., :3] * a[..., None]
    return rgb_pm, a


def frame_distance(ta: Tuple[np.ndarray, np.ndarray], tb: Tuple[np.ndarray, np.ndarray]) -> float:
    return float(np.mean(np.abs(ta[0] - tb[0])) + 80.0 * np.mean(np.abs(ta[1] - tb[1])))


def find_best_loop(
    frames_rgba: Sequence[np.ndarray],
    src_fps: float,
    n_out: int = 8,
    pmin_24: int = 12,
    pmax_24: int = 34,
    min_base: float = 0.35,
    start_min: int = 3,
    top_k: int = 5,
) -> Tuple[LoopMatch, List[LoopMatch]]:
    """Find the tightest closing loop minimizing seam / mean_step_motion."""
    n = len(frames_rgba)
    if n < 6:
        raise ValueError(f"Need at least 6 frames for loop extraction, got {n}")
    thumbs = [_score_thumb(f) for f in frames_rgba]
    steps = np.array([frame_distance(thumbs[i], thumbs[i + 1]) for i in range(n - 1)], dtype=np.float64)

    scale = src_fps / 24.0
    pmin = max(4, int(round(pmin_24 * scale)))
    pmax = min(n - 1 - start_min, max(pmin, int(round(pmax_24 * scale))))
    if pmax < pmin:
        pmin = max(2, min(n - 2, pmin))
        pmax = max(pmin, n - 1 - min(start_min, n - 2))

    candidates: List[LoopMatch] = []
    # Prefix sum for O(1) mean step motion.
    csum = np.concatenate([[0.0], np.cumsum(steps)])
    s_lo = min(start_min, max(0, n - pmin - 1))
    for s in range(s_lo, n - pmin):
        for p in range(pmin, min(pmax, n - 1 - s) + 1):
            base = float((csum[s + p] - csum[s]) / p)
            if base < min_base:
                continue
            seam = frame_distance(thumbs[s], thumbs[s + p])
            score = seam / base
            fps = float(max(5.0, min(14.0, round(n_out * src_fps / p, 1))))
            idxs = [s + int(round(k * p / n_out)) for k in range(n_out)]
            candidates.append(
                LoopMatch(start=s, period=p, score=score, base_motion=base, fps=fps, indices=idxs)
            )

    if not candidates:
        # Fallback: relax min_base to 1e-6 so static/very subtle clips still return a match.
        p = max(1, min(pmin, n - 1))
        s = min(s_lo, max(0, n - 1 - p))
        base = max(1e-6, float(np.mean(steps[s : s + p])))
        seam = frame_distance(thumbs[s], thumbs[s + p])
        fps = float(max(5.0, min(14.0, round(n_out * src_fps / p, 1))))
        idxs = [min(n - 1, s + int(round(k * p / n_out))) for k in range(n_out)]
        m = LoopMatch(start=s, period=p, score=seam / base, base_motion=base, fps=fps, indices=idxs)
        return m, [m]

    candidates.sort(key=lambda c: c.score)
    return candidates[0], candidates[:top_k]


def find_attack_span(
    frames_rgba: Sequence[np.ndarray],
    src_fps: float,
    n_out: int = 8,
) -> AttackSpan:
    """Extract the active motion window of a one-shot attack clip."""
    n = len(frames_rgba)
    if n < 2:
        raise ValueError(f"Need at least 2 frames for attack extraction, got {n}")
    thumbs = [_score_thumb(f) for f in frames_rgba]
    rest = thumbs[0]
    dists = np.array([frame_distance(t, rest) for t in thumbs], dtype=np.float64)
    max_d = float(np.max(dists))
    thr = max(1.5, 0.12 * max_d)
    active = np.flatnonzero(dists >= thr)
    if len(active) == 0:
        first, last = 0, n - 1
    else:
        first = max(0, int(active[0]) - 2)
        last = min(n - 1, int(active[-1]) + 2)
    if last <= first:
        first, last = 0, n - 1

    span = last - first
    idxs = [first + int(round(k * span / max(1, n_out - 1))) for k in range(n_out)]
    peak_src = int(np.argmax(dists))
    contact_frame = int(np.argmin([abs(i - peak_src) for i in idxs]))
    fps = float(max(8.0, min(12.0, round(n_out * src_fps / max(1, span), 1))))
    return AttackSpan(
        start=first,
        end=last,
        peak_src=peak_src,
        contact_frame=contact_frame,
        fps=fps,
        indices=idxs,
    )


def opaque_bbox(rgba: np.ndarray, alpha_min: int = 16) -> Optional[Tuple[int, int, int, int]]:
    """Return (x0, y0, x1, y1) inclusive-exclusive bbox of opaque pixels, or None."""
    ys, xs = np.nonzero(rgba[..., 3] >= alpha_min)
    if len(xs) == 0:
        return None
    return int(xs.min()), int(ys.min()), int(xs.max()) + 1, int(ys.max()) + 1


def figure_width_fraction(frames: Sequence[np.ndarray], pivot_x: int) -> float:
    """Width of the smallest pivot-centred interval covering the opaque figure in every frame."""
    half_width_frac = max(
        (max(pivot_x - box[0], box[2] - pivot_x) / frame.shape[1]
         for frame in frames if (box := opaque_bbox(frame))),
        default=0,
    )
    return math.ceil(2 * half_width_frac * 10_000) / 10_000


BODY_ALPHA_MIN = 96
BODY_OPEN_RADIUS = 2


def _binary_open(mask: np.ndarray, radius: int) -> np.ndarray:
    """Morphological opening with a (2r+1)-square: drops strokes thinner than 2r+1 px (spear shafts, pikes, bow staves)."""
    k = 2 * radius + 1

    def sweep(m: np.ndarray, op) -> np.ndarray:
        for axis in (0, 1):
            pad = [(0, 0), (0, 0)]
            pad[axis] = (radius, radius)
            win = np.lib.stride_tricks.sliding_window_view(np.pad(m, pad, constant_values=False), k, axis=axis)
            m = op(win, axis=-1)
        return m

    return sweep(sweep(mask, np.all), np.any)


def body_height_fraction(frames: Sequence[np.ndarray], pivot_y: int) -> float:
    """Median height from the ground pivot to the top of the figure's body, ignoring thin weapons (#1475).

    The raw bbox height (`figureHeightFrac`) counts a spear tip above the head, so a spearman and an unarmed settler
    scaled to the same bbox end up with very different bodies. Opening the alpha mask removes poles, pikes and bow
    staves a few pixels wide but keeps heads, crests, horses and hulls."""
    heights = []
    for frame in frames:
        body = _binary_open(frame[..., 3] >= BODY_ALPHA_MIN, BODY_OPEN_RADIUS)
        rows = np.nonzero(body.any(axis=1))[0]
        if len(rows):
            heights.append((pivot_y - int(rows.min())) / frame.shape[0])
    return round(float(np.median(heights)), 4) if heights else 0.0


def body_width_fraction(frames: Sequence[np.ndarray], pivot_x: int) -> float:
    """`figure_width_fraction` of the body alone: a pike or spear held out to the side may overhang the token."""
    bodies = []
    for frame in frames:
        body = np.zeros_like(frame)
        body[..., 3] = _binary_open(frame[..., 3] >= BODY_ALPHA_MIN, BODY_OPEN_RADIUS) * 255
        bodies.append(body)
    return figure_width_fraction(bodies, pivot_x)


def sheet_cells(sheet: np.ndarray, cell: int) -> List[np.ndarray]:
    """The se-facing row of a packed sheet (the sw row is its mirror)."""
    return [sheet[:cell, x:x + cell] for x in range(0, sheet.shape[1], cell)]


def foot_anchor(rgba: np.ndarray, alpha_min: int = 16) -> Tuple[float, float, int]:
    """Return (foot_cx, foot_y, height) from the bottom 8% band of opaque pixels."""
    bb = opaque_bbox(rgba, alpha_min=alpha_min)
    if bb is None:
        h, w = rgba.shape[:2]
        return w / 2.0, float(h - 1), 0
    x0, y0, x1, y1 = bb
    height = y1 - y0
    band_y0 = max(y0, y1 - max(2, int(round(height * 0.08))))
    sub = rgba[band_y0:y1, x0:x1, 3] >= alpha_min
    _, bxs = np.nonzero(sub)
    cx = float(x0 + np.mean(bxs)) if len(bxs) > 0 else (x0 + x1) / 2.0
    return cx, float(y1), height


def scale_about_feet(rgba: np.ndarray, scale: float, target_cx: Optional[float] = None) -> np.ndarray:
    """Scale an RGBA frame about its foot anchor using premultiplied alpha."""
    if abs(scale - 1.0) < 1e-4 and target_cx is None:
        return rgba
    h, w = rgba.shape[:2]
    cx, foot_y, _ = foot_anchor(rgba)
    if target_cx is None:
        target_cx = w / 2.0
    nw = max(1, int(round(w * scale)))
    nh = max(1, int(round(h * scale)))
    scaled = premultiply_resize(rgba, (nw, nh), Image.LANCZOS)
    out = np.zeros((h, w, 4), dtype=np.uint8)
    dx = int(round(target_cx - cx * scale))
    dy = int(round(foot_y - foot_y * scale))
    sx0 = max(0, -dx)
    sy0 = max(0, -dy)
    dx0 = max(0, dx)
    dy0 = max(0, dy)
    cw = min(nw - sx0, w - dx0)
    ch = min(nh - sy0, h - dy0)
    if cw > 0 and ch > 0:
        out[dy0 : dy0 + ch, dx0 : dx0 + cw] = scaled[sy0 : sy0 + ch, sx0 : sx0 + cw]
    return out


def crop_padded(rgba: np.ndarray, box: Tuple[int, int, int, int]) -> np.ndarray:
    """Crop (x0, y0, x1, y1) with transparent zero-padding if box extends beyond image bounds."""
    x0, y0, x1, y1 = box
    h, w = rgba.shape[:2]
    cw, ch = x1 - x0, y1 - y0
    out = np.zeros((ch, cw, 4), dtype=np.uint8)
    sx0 = max(0, x0)
    sy0 = max(0, y0)
    sx1 = min(w, x1)
    sy1 = min(h, y1)
    if sx1 > sx0 and sy1 > sy0:
        out[sy0 - y0 : sy1 - y0, sx0 - x0 : sx1 - x0] = rgba[sy0:sy1, sx0:sx1]
    return out


def quantize_pixel_mode(
    frames_by_cycle: Dict[str, List[np.ndarray]],
    pixel_height: int = 80,
    cell_size: int = 128,
    palette_colors: int = 26,
    outline_strength: float = 0.38,
) -> Dict[str, List[np.ndarray]]:
    """Convert aligned frames to crisp pixel-art mode with shared unit palette + 1px inner outline."""
    # Downscale all frames to pixel_height square first, boost contrast & saturation.
    small_cycles: Dict[str, List[np.ndarray]] = {}
    opaque_rgb_samples: List[np.ndarray] = []
    for cname, flist in frames_by_cycle.items():
        slist: List[np.ndarray] = []
        for fr in flist:
            s = premultiply_resize(fr, (pixel_height, pixel_height), Image.BOX)
            rgb_im = Image.fromarray(s[..., :3], mode="RGB")
            rgb_im = ImageEnhance.Contrast(rgb_im).enhance(1.12)
            rgb_im = ImageEnhance.Color(rgb_im).enhance(1.12)
            s_enh = s.copy()
            s_enh[..., :3] = np.asarray(rgb_im, dtype=np.uint8)
            # Crisp alpha cutoff for pixel art.
            s_enh[..., 3] = np.where(s_enh[..., 3] >= 128, 255, 0).astype(np.uint8)
            s_enh[s_enh[..., 3] == 0, :3] = 0
            slist.append(s_enh)
            opaque = s_enh[s_enh[..., 3] > 0, :3]
            if len(opaque) > 0:
                opaque_rgb_samples.append(opaque)
        small_cycles[cname] = slist

    # Build one shared MEDIANCUT palette across all cycles of the unit.
    if opaque_rgb_samples:
        all_px = np.concatenate(opaque_rgb_samples, axis=0)
        side = int(math.ceil(math.sqrt(len(all_px))))
        padded = np.zeros((side * side, 3), dtype=np.uint8)
        padded[: len(all_px)] = all_px
        pal_img = Image.fromarray(padded.reshape((side, side, 3)), mode="RGB").quantize(
            colors=palette_colors, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE
        )
    else:
        pal_img = None

    out_cycles: Dict[str, List[np.ndarray]] = {}
    for cname, slist in small_cycles.items():
        olist: List[np.ndarray] = []
        for s in slist:
            if pal_img is not None:
                q_rgb = np.asarray(
                    Image.fromarray(s[..., :3], mode="RGB")
                    .quantize(palette=pal_img, dither=Image.Dither.NONE)
                    .convert("RGB"),
                    dtype=np.uint8,
                )
            else:
                q_rgb = s[..., :3].copy()
            alpha = s[..., 3]
            opaque = alpha > 0
            # 4-neighbour inner-edge darkened 1px outline.
            padded_op = np.pad(opaque, 1, mode="constant", constant_values=False)
            has_trans_nb = (
                (~padded_op[:-2, 1:-1])
                | (~padded_op[2:, 1:-1])
                | (~padded_op[1:-1, :-2])
                | (~padded_op[1:-1, 2:])
            )
            inner_edge = opaque & has_trans_nb
            q_rgb = q_rgb.astype(np.float32)
            q_rgb[inner_edge] *= 1.0 - outline_strength
            res = np.zeros_like(s)
            res[..., :3] = np.clip(np.round(q_rgb), 0, 255).astype(np.uint8)
            res[..., 3] = alpha
            res[~opaque, :3] = 0
            if pixel_height != cell_size:
                # Upscale with NEAREST so crisp pixels survive into the cell canvas.
                res = np.asarray(
                    Image.fromarray(res, mode="RGBA").resize((cell_size, cell_size), Image.NEAREST),
                    dtype=np.uint8,
                )
            olist.append(res)
        out_cycles[cname] = olist
    return out_cycles


def reframe_still(
    in_path: str,
    out_path: str,
    canvas_size: int = WORK_SIZE,
    height_frac: float = 0.58,
    feet_frac: float = 0.82,
) -> dict:
    """Composite a keyed unit still onto flat #FF00FF at 58% height with feet at 82%."""
    im = Image.open(in_path).convert("RGBA")
    arr = np.asarray(im, dtype=np.uint8)
    bb = opaque_bbox(arr, alpha_min=16)
    if bb is None:
        raise ValueError(f"No opaque pixels in {in_path}")
    x0, y0, x1, y1 = bb
    crop = arr[y0:y1, x0:x1]
    conflict = check_key_conflict(crop)

    target_h = max(1, int(round(canvas_size * height_frac)))
    scale = target_h / float(crop.shape[0])
    target_w = max(1, int(round(crop.shape[1] * scale)))
    if target_w > int(canvas_size * 0.86):
        scale = (canvas_size * 0.86) / float(crop.shape[1])
        target_w = max(1, int(round(crop.shape[1] * scale)))
        target_h = max(1, int(round(crop.shape[0] * scale)))

    resized = premultiply_resize(crop, (target_w, target_h), Image.LANCZOS)
    bg = Image.new("RGBA", (canvas_size, canvas_size), (*KEY_RGB, 255))
    fg = Image.fromarray(resized, mode="RGBA")
    dx = (canvas_size - target_w) // 2
    dy = int(round(canvas_size * feet_frac)) - target_h
    bg.alpha_composite(fg, (dx, dy))
    os.makedirs(os.path.dirname(os.path.abspath(out_path)), exist_ok=True)
    bg.convert("RGB").save(out_path, optimize=True)
    return {
        "input": in_path,
        "output": out_path,
        "canvas": [canvas_size, canvas_size],
        "figure_size": [target_w, target_h],
        "feet_y": dy + target_h,
        "magenta_conflict_ratio": round(conflict, 5),
    }


def pack_sheet(se_frames: Sequence[np.ndarray], sw_frames: Sequence[np.ndarray]) -> Image.Image:
    """Pack 2 rows (se, sw) x N columns into a single RGBA atlas."""
    n = len(se_frames)
    ch, cw = se_frames[0].shape[:2]
    sheet = np.zeros((ch * 2, cw * n, 4), dtype=np.uint8)
    for i, fr in enumerate(se_frames):
        sheet[0:ch, i * cw : (i + 1) * cw] = fr
    for i, fr in enumerate(sw_frames):
        sheet[ch : 2 * ch, i * cw : (i + 1) * cw] = fr
    return Image.fromarray(sheet, mode="RGBA")


def save_preview_gif(frames: Sequence[np.ndarray], out_path: str, fps: float, bg_rgb=(214, 203, 178)) -> None:
    """Save a vellum-backed animated GIF for quick visual review of loop smoothness."""
    pil_frames: List[Image.Image] = []
    for fr in frames:
        bg = Image.new("RGBA", (fr.shape[1], fr.shape[0]), (*bg_rgb, 255))
        bg.alpha_composite(Image.fromarray(fr, mode="RGBA"))
        pil_frames.append(bg.convert("P", palette=Image.ADAPTIVE))
    duration_ms = max(20, int(round(1000.0 / max(1.0, fps))))
    pil_frames[0].save(
        out_path,
        save_all=True,
        append_images=pil_frames[1:],
        duration=duration_ms,
        loop=0,
    )


def parse_window(spec: str) -> Tuple[int, int]:
    parts = spec.split(":")
    if len(parts) != 2:
        raise ValueError(f"Expected pmin:pmax, got {spec!r}")
    return int(parts[0]), int(parts[1])


def find_cycle_loop(
    frames_rgba: Sequence[np.ndarray], src_fps: float, n_out: int, cycle: str,
    archetype: str, window: Optional[Tuple[int, int]],
) -> Tuple[LoopMatch, List[LoopMatch]]:
    idle = cycle == "idle"
    if window is None:
        window = IDLE_WINDOW if idle else ARCHETYPE_MOVE_WINDOWS[archetype]
    pmin, pmax = window
    return find_best_loop(
        frames_rgba, src_fps, n_out=n_out, pmin_24=pmin, pmax_24=pmax,
        min_base=0.05 if idle else 0.35,
    )


def cmd_reframe(args: argparse.Namespace) -> int:
    res = reframe_still(
        args.input,
        args.output,
        canvas_size=args.size,
        height_frac=args.height_frac,
        feet_frac=args.feet_frac,
    )
    print(json.dumps(res, indent=2))
    if res["magenta_conflict_ratio"] >= 0.01:
        print(
            f"WARNING: {res['magenta_conflict_ratio'] * 100:.2f}% of opaque pixels trip the #FF00FF key (>= 1%).",
            file=sys.stderr,
        )
    return 0


def cmd_report(args: argparse.Namespace) -> int:
    frames_rgb, info = decode_video(args.clip, work_size=args.work_size)
    frames_rgba = [chroma_key_despill(f, despill_strength=args.despill) for f in frames_rgb]
    magenta_counts = [count_residual_magenta(f) for f in frames_rgba]
    report: dict = {
        "clip": args.clip,
        "source": {"width": info.width, "height": info.height, "fps": round(info.fps, 3), "frames": len(frames_rgba)},
        "residual_magenta": {"max": max(magenta_counts), "mean": round(float(np.mean(magenta_counts)), 2)},
    }
    if args.cycle == "attack":
        span = find_attack_span(frames_rgba, info.fps, n_out=args.frames)
        report["attack"] = {
            "start": span.start,
            "end": span.end,
            "peak_src": span.peak_src,
            "contact_frame": span.contact_frame,
            "fps": span.fps,
            "indices": span.indices,
        }
    else:
        window = parse_window(args.window) if args.window else None
        best, top = find_cycle_loop(frames_rgba, info.fps, args.frames, args.cycle, args.archetype, window)
        report["best"] = best.__dict__
        report["top_candidates"] = [c.__dict__ for c in top]
    print(json.dumps(report, indent=2))
    return 0


def cmd_build(args: argparse.Namespace) -> int:
    clips: Dict[str, str] = {}
    for item in args.clip:
        if "=" not in item:
            raise ValueError(f"--clip expects cycle=path, got {item!r}")
        cname, path = item.split("=", 1)
        clips[cname] = path
    if not clips:
        raise ValueError("Provide at least one --clip cycle=path")

    windows: Dict[str, Tuple[int, int]] = {}
    for item in args.window or []:
        cname, wspec = item.split("=", 1)
        windows[cname] = parse_window(wspec)

    extracted: Dict[str, List[np.ndarray]] = {}
    cycle_meta: Dict[str, dict] = {}
    qa_summary: Dict[str, dict] = {}

    for cname, path in clips.items():
        frames_rgb, info = decode_video(path, work_size=args.work_size)
        frames_rgba = [chroma_key_despill(f, despill_strength=args.despill) for f in frames_rgb]
        if cname == "attack":
            span = find_attack_span(frames_rgba, info.fps, n_out=args.frames)
            picked = [frames_rgba[i] for i in span.indices]
            cycle_meta[cname] = {
                "fps": {"se": span.fps, "sw": span.fps},
                "loop": False,
                "contactFrame": span.contact_frame,
            }
            qa_summary[cname] = {
                "span": [span.start, span.end],
                "contact_frame": span.contact_frame,
                "max_residual_magenta": max(count_residual_magenta(f) for f in picked),
            }
        else:
            best, _ = find_cycle_loop(
                frames_rgba, info.fps, args.frames, cname, args.archetype, windows.get(cname),
            )
            picked = [frames_rgba[i] for i in best.indices]
            cycle_meta[cname] = {
                "fps": {"se": best.fps, "sw": best.fps},
                "loop": True,
            }
            qa_summary[cname] = {
                "start": best.start,
                "period": best.period,
                "seam_score": round(best.score, 4),
                "base_motion": round(best.base_motion, 4),
                "max_residual_magenta": max(count_residual_magenta(f) for f in picked),
            }
        extracted[cname] = picked

    # Stage D: Foot-anchor height normalization across cycles (reference = first cycle, ideally idle/move).
    ref_cycle = "idle" if "idle" in extracted else ("move" if "move" in extracted else next(iter(extracted)))
    ref_heights = [foot_anchor(f)[2] for f in extracted[ref_cycle]]
    ref_median_h = float(np.median([h for h in ref_heights if h > 0] or [1]))
    ref_foot_ys = [foot_anchor(f)[1] for f in extracted[ref_cycle]]
    ref_foot_y = float(np.median(ref_foot_ys))

    normalized: Dict[str, List[np.ndarray]] = {}
    for cname, flist in extracted.items():
        hs = [foot_anchor(f)[2] for f in flist]
        med_h = float(np.median([h for h in hs if h > 0] or [ref_median_h]))
        scale = ref_median_h / med_h if med_h > 0 else 1.0
        nlist: List[np.ndarray] = []
        for fr in flist:
            cx, fy, _ = foot_anchor(fr)
            target_cx = (args.work_size / 2.0) if args.stabilize_x else cx
            fr_s = scale_about_feet(fr, scale, target_cx=target_cx)
            # Align foot_y to ref_foot_y vertically so transitions never hop.
            _, fy2, _ = foot_anchor(fr_s)
            dy = int(round(ref_foot_y - fy2))
            if dy != 0:
                h, w = fr_s.shape[:2]
                shifted = np.zeros_like(fr_s)
                if dy > 0:
                    shifted[dy:, :] = fr_s[: h - dy, :]
                else:
                    shifted[: h + dy, :] = fr_s[-dy:, :]
                fr_s = shifted
            nlist.append(fr_s)
        normalized[cname] = nlist

    # Shared square crop box across all cycles, centered horizontally on work_size/2 with 4% margin.
    all_frames = [fr for flist in normalized.values() for fr in flist]
    bbs = [opaque_bbox(fr) for fr in all_frames]
    bbs = [b for b in bbs if b is not None]
    if not bbs:
        raise ValueError("All extracted frames are empty after chroma keying")
    ux0 = min(b[0] for b in bbs)
    uy0 = min(b[1] for b in bbs)
    ux1 = max(b[2] for b in bbs)
    uy1 = max(b[3] for b in bbs)

    cx_box = args.work_size / 2.0
    if args.center_feet:
        cx_box = float(np.median([foot_anchor(f)[0] for f in normalized[ref_cycle]]))
    half_w = max(cx_box - ux0, ux1 - cx_box)
    box_h = uy1 - uy0
    # Place feet at 89% down the square crop so the pivot matches miniature geometry.
    # Ensure tall, narrow figures (e.g. Settler without a wide weapon) still clear y=0.
    feet_frac = 0.89
    above_feet = max(1.0, ref_foot_y - uy0)
    below_feet = max(0.0, uy1 - ref_foot_y)
    min_side_y = max(
        above_feet * 1.06 / feet_frac,
        (below_feet * 1.06 / (1.0 - feet_frac)) if below_feet > 0 else 0.0,
    )
    side = int(math.ceil(max(2.0 * half_w * 1.06, box_h * 1.06, min_side_y)))
    side = max(16, side)
    bx0 = int(round(cx_box - side / 2.0))
    feet_in_box = int(round(side * feet_frac))
    by0 = int(round(ref_foot_y - feet_in_box))
    shared_box = (bx0, by0, bx0 + side, by0 + side)

    cropped_se: Dict[str, List[np.ndarray]] = {}
    for cname, flist in normalized.items():
        cropped_se[cname] = [crop_padded(fr, shared_box) for fr in flist]

    # Downscale to final cell size (painterly HD or pixel-art mode).
    cell = args.cell
    if args.mode == "pixel":
        final_se = quantize_pixel_mode(
            cropped_se,
            pixel_height=args.pixel_height,
            cell_size=cell,
            palette_colors=args.palette_colors,
        )
    else:
        final_se = {
            cname: [premultiply_resize(fr, (cell, cell), Image.LANCZOS) for fr in flist]
            for cname, flist in cropped_se.items()
        }

    pivot_x = cell // 2
    pivot_y = int(round(cell * (feet_in_box / float(side))))

    os.makedirs(args.out_dir, exist_ok=True)
    ext = args.format
    written_files: Dict[str, int] = {}

    for cname, se_list in final_se.items():
        sw_list = [np.ascontiguousarray(fr[:, ::-1, :]) for fr in se_list]
        sheet = pack_sheet(se_list, sw_list)
        stem = f"{args.slug}-{cname}-sheet.{ext}"
        out_path = os.path.join(args.out_dir, stem)
        if ext == "webp":
            sheet.save(out_path, format="WEBP", quality=args.webp_quality, method=6)
        else:
            sheet.save(out_path, format="PNG", optimize=True)
        written_files[stem] = os.path.getsize(out_path)
        cycle_meta[cname]["sheet"] = stem

        if args.preview_dir:
            os.makedirs(args.preview_dir, exist_ok=True)
            save_preview_gif(
                se_list,
                os.path.join(args.preview_dir, f"{args.slug}-{cname}-se.gif"),
                cycle_meta[cname]["fps"]["se"],
            )

    meta = {
        "slug": args.slug,
        "mode": args.mode,
        "cell": [cell, cell],
        "pivot": [pivot_x, pivot_y],
        "figureHeightFrac": round(ref_median_h / float(side), 4),
        "facings": ["se", "sw"],
        "frames": args.frames,
        "cycles": cycle_meta,
    }
    if args.mode == "painterly":
        # Attack poses may extend a weapon beyond the standing figure. Scale idle and movement
        # to fit at rest, then use that same scale for every cycle and both facings.
        travel_frames = [frame for cycle in ("idle", "move") for frame in final_se.get(cycle, [])]
        scale_frames = travel_frames or final_se[ref_cycle]
        mirrored_frames = [frame[:, ::-1, :] for frame in scale_frames]
        meta["figureWidthFrac"] = figure_width_fraction(scale_frames + mirrored_frames, pivot_x)
        meta["bodyHeightFrac"] = body_height_fraction(final_se.get("idle") or final_se[ref_cycle], pivot_y)
        meta["bodyWidthFrac"] = body_width_fraction(scale_frames + mirrored_frames, pivot_x)
    meta_path = os.path.join(args.out_dir, f"{args.slug}-anim.json")
    with open(meta_path, "w", encoding="utf-8") as fh:
        json.dump(meta, fh, indent=2)
        fh.write("\n")

    print(
        json.dumps(
            {
                "slug": args.slug,
                "mode": args.mode,
                "meta": meta_path,
                "sheets_bytes": written_files,
                "qa": qa_summary,
            },
            indent=2,
        )
    )
    return 0


def cmd_measure(args: argparse.Namespace) -> int:
    """Re-measure `bodyHeightFrac` / `bodyWidthFrac` from the packed sheets of existing painterly anim JSONs (no art changes)."""
    for path in args.meta:
        with open(path, encoding="utf-8") as fh:
            meta = json.load(fh)
        cell = meta["cell"][0]

        def cells(cycle: str) -> List[np.ndarray]:
            sheet = Image.open(os.path.join(os.path.dirname(path), meta["cycles"][cycle]["sheet"])).convert("RGBA")
            return sheet_cells(np.asarray(sheet), cell)

        idle = cells("idle")
        travel = idle + (cells("move") if "move" in meta["cycles"] else [])
        meta["bodyHeightFrac"] = body_height_fraction(idle, meta["pivot"][1])
        meta["bodyWidthFrac"] = body_width_fraction(travel + [f[:, ::-1] for f in travel], meta["pivot"][0])
        with open(path, "w", encoding="utf-8") as fh:
            json.dump(meta, fh, indent=2)
            fh.write("\n")
        print(f"{meta['slug']}: bodyHeightFrac={meta['bodyHeightFrac']} bodyWidthFrac={meta['bodyWidthFrac']}")
    return 0


def build_parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(description="Legatum 2D animated unit spritesheet pipeline")
    sub = p.add_subparsers(dest="cmd", required=True)

    p_ref = sub.add_parser("reframe", help="Reframe a keyed unit still onto 960x960 #FF00FF")
    p_ref.add_argument("input", help="Keyed RGBA unit image (e.g. spearman-panel.png)")
    p_ref.add_argument("output", help="Output 960x960 RGB PNG on #FF00FF")
    p_ref.add_argument("--size", type=int, default=WORK_SIZE)
    p_ref.add_argument("--height-frac", type=float, default=0.58)
    p_ref.add_argument("--feet-frac", type=float, default=0.82)
    p_ref.set_defaults(func=cmd_reframe)

    p_rep = sub.add_parser("report", help="Inspect a raw #FF00FF clip and report seam scores")
    p_rep.add_argument("clip", help="Input MP4/MOV clip on #FF00FF")
    p_rep.add_argument("--cycle", choices=["idle", "move", "attack"], default="move")
    p_rep.add_argument("--archetype", choices=sorted(ARCHETYPE_MOVE_WINDOWS), default="infantry")
    p_rep.add_argument("--window", help="Override pmin:pmax at 24fps (e.g. 16:44)")
    p_rep.add_argument("--frames", type=int, default=8)
    p_rep.add_argument("--work-size", type=int, default=WORK_SIZE)
    p_rep.add_argument("--despill", type=float, default=0.6)
    p_rep.set_defaults(func=cmd_report)

    p_bld = sub.add_parser("build", help="Extract, normalize, and pack unit spritesheets + meta.json")
    p_bld.add_argument("--slug", required=True, help="Unit art slug (e.g. spearman)")
    p_bld.add_argument("--clip", action="append", required=True, help="cycle=path.mp4 (repeatable)")
    p_bld.add_argument("--out-dir", required=True, help="Output directory for sheets + anim.json")
    p_bld.add_argument("--mode", choices=["painterly", "pixel"], default="painterly")
    p_bld.add_argument("--archetype", choices=sorted(ARCHETYPE_MOVE_WINDOWS), default="infantry")
    p_bld.add_argument("--window", action="append", help="Override cycle=pmin:pmax (repeatable)")
    p_bld.add_argument("--frames", type=int, default=8)
    p_bld.add_argument("--cell", type=int, default=128)
    p_bld.add_argument("--pixel-height", type=int, default=80)
    p_bld.add_argument("--palette-colors", type=int, default=26)
    p_bld.add_argument("--format", choices=["webp", "png"], default="webp")
    p_bld.add_argument("--webp-quality", type=int, default=90)
    p_bld.add_argument("--work-size", type=int, default=WORK_SIZE)
    p_bld.add_argument("--despill", type=float, default=0.6)
    p_bld.add_argument("--stabilize-x", action="store_true", help="Center each frame on its foot X centroid")
    p_bld.add_argument(
        "--center-feet",
        action="store_true",
        help="Centre the cell on the figure's feet instead of the clip's middle, so a long level weapon does not push him off his ring",
    )
    p_bld.add_argument("--preview-dir", help="Optional directory to write animated review GIFs")
    p_bld.set_defaults(func=cmd_build)

    p_meas = sub.add_parser("measure", help="Re-measure bodyHeightFrac for existing painterly anim JSONs")
    p_meas.add_argument("meta", nargs="+", help="Paths to *-anim.json files")
    p_meas.set_defaults(func=cmd_measure)

    return p


def main(argv: Optional[Sequence[str]] = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    return args.func(args)


if __name__ == "__main__":
    sys.exit(main())
