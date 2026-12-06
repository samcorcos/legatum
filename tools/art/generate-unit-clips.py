#!/usr/bin/env python3
"""Generate Image-to-Video (I2V) treadmill clips for Legatum unit sprites via Gemini Omni 1.2 Flash.

Uses Google's Interactions API (`gemini-omni-1.2-flash`, `v1beta`) with $GEMINI_API_KEY
against generativelanguage.googleapis.com (never prints or logs the key).

Usage:
  python3 tools/art/generate-unit-clips.py --unit spearman --keyframe path/to/still.png --out-dir /tmp/clips --dry-run
  python3 tools/art/generate-unit-clips.py --unit spearman --keyframe path/to/still.png --out-dir /tmp/clips --cycles idle move attack

Note: Gemini Omni 1.2 Flash outputs 16:9 or 9:16 at 24 fps (3-15s single-image; 3-10s first+last frame).
This script pads any square #FF00FF keyframe horizontally with flat #FF00FF to 16:9 (1280x720) before
submitting, and `tools/art/unit-sprite-sheet.py` crops/squares the decoded frames back cleanly.
Raw MP4 clips stay out of git (write them to a scratch/tmp dir or upload to R2 per sources-manifest.json).
"""
from __future__ import annotations

import argparse
import base64
import io
import json
import os
import sys
import time
import urllib.error
import urllib.request
from typing import Dict, List, Optional

from PIL import Image

API_BASE = "https://generativelanguage.googleapis.com/v1beta"
DEFAULT_MODEL = "gemini-omni-1.2-flash"
KEY_RGB = (255, 0, 255)

TECHNICAL_TAIL_PAINTERLY = (
    "A single continuous shot, no scene cuts. "
    "Stays centred on the same spot and does not travel across the frame. "
    "Locked static camera, no zoom, no pan, flat solid bright magenta (#FF00FF) background "
    "with no glow, no light spill, and no ground shadow. "
    "Refined hand-painted historical miniature style matching the exact colours, brushwork, "
    "armour, weapon, and proportions of the input frame. Silent, no music, no speech, no text."
)

FACING_LOCK_SE = (
    "Always faces diagonally toward the bottom-right corner of the frame "
    "(oblique three-quarter front view from slightly above, keeping the exact angle of the first frame), "
    "never turning into a flat side profile or facing the camera."
)

UNIT_PROMPTS: Dict[str, Dict[str, str]] = {
    "spearman": {
        "idle": (
            "Animate this miniature standing idle in place in a subtle calm breathing loop: "
            "chest rises and falls slightly, shield and upright spear shift a fraction, cloak hem settles gently. "
            "Both feet stay firmly planted on the exact same spot."
        ),
        "move": (
            "Game sprite animation on a treadmill: the ancient bronze-armoured spearman immediately "
            "marches in place and keeps marching steadily for the entire clip without slowing down or stopping. "
            "Rhythmic heel-to-toe stride in place, bronze shield held steady across the body, upright wooden spear "
            "bobbing slightly with each step, red cloak swaying naturally."
        ),
        "attack": (
            "Perform one crisp forward spear thrust diagonally toward the bottom-right, bracing behind the bronze "
            "shield, then smoothly withdraw back to the exact starting ready pose. "
            "Snappy anticipation, fast thrust, short controlled recovery."
        ),
    },
    "keshig": {
        "idle": (
            "Mounted horse archer waiting in place, subtle calm idle loop: the horse shifts weight gently, "
            "ears flick, tail and mane sway slightly, rider breathes steadily with bow at the ready. Hooves stay planted."
        ),
        "move": (
            "Game sprite animation on a treadmill: the Mongol horse archer's horse immediately canters in place "
            "at a steady rhythmic pace for the entire clip without slowing down or stopping, all four legs cycling "
            "naturally in a smooth four-beat gait, mane and tail flowing, rider balanced smoothly with composite bow steady."
        ),
        "attack": (
            "From the saddle, draws the composite bowstring smoothly back, looses one arrow diagonally along the "
            "bottom-right facing direction (never aiming sideways), and returns cleanly to the exact starting ready pose. "
            "Horse stays steady beneath the rider."
        ),
    },
    "field-cannon": {
        "idle": (
            "Artillery gunner and brass field cannon at the ready in place: subtle calm breathing loop, "
            "gunner shifts weight slightly with wooden rammer held upright, hand resting on the bronze barrel, "
            "cannon carriage and spoked wheels completely still."
        ),
        "move": (
            "Game sprite animation on a treadmill: the Napoleonic artilleryman walks steadily in place beside "
            "the wheeled brass field cannon as the carriage rolls forward at a slow, steady march pace for the entire clip, "
            "wooden spoked wheels turning slowly and smoothly, slight natural bounce of the carriage."
        ),
        "attack": (
            "The brass field cannon fires one shot diagonally toward the bottom-right: brief white-grey gunpowder "
            "puff at the muzzle (contained near the barrel, never touching the magenta backdrop edge), short sharp "
            "backward recoil of the bronze barrel and wheeled carriage, gunner braces and steps with the recoil, "
            "then carriage and gunner reset smoothly to the exact starting ready pose."
        ),
    },
}


def api_key() -> str:
    k = os.environ.get("GEMINI_API_KEY", "").strip()
    if not k:
        raise RuntimeError("GEMINI_API_KEY is not set in the environment.")
    return k


def api_request(method: str, url: str, body: Optional[dict] = None, timeout: int = 180) -> bytes:
    headers = {"x-goog-api-key": api_key()}
    data = None
    if body is not None:
        headers["Content-Type"] = "application/json"
        data = json.dumps(body).encode("utf-8")
    req = urllib.request.Request(url, data=data, headers=headers, method=method)
    try:
        with urllib.request.urlopen(req, timeout=timeout) as resp:
            return resp.read()
    except urllib.error.HTTPError as err:
        detail = err.read().decode("utf-8", errors="replace")[:800]
        raise RuntimeError(f"HTTP {err.code} from {url}: {detail}") from err


def pad_keyframe_to_aspect(keyframe_path: str, aspect: str = "16:9") -> bytes:
    """Pad a square #FF00FF keyframe to 16:9 (1280x720) or 9:16 (720x1280) with flat #FF00FF."""
    im = Image.open(keyframe_path).convert("RGB")
    target = (1280, 720) if aspect == "16:9" else (720, 1280)
    tw, th = target
    scale = min(tw / im.width, th / im.height)
    nw = max(1, int(round(im.width * scale)))
    nh = max(1, int(round(im.height * scale)))
    resized = im.resize((nw, nh), Image.LANCZOS)
    canvas = Image.new("RGB", target, KEY_RGB)
    canvas.paste(resized, ((tw - nw) // 2, th - nh))
    buf = io.BytesIO()
    canvas.save(buf, format="PNG", optimize=True)
    return buf.getvalue()


def build_prompt(unit: str, cycle: str, pin_end: bool) -> str:
    clause = UNIT_PROMPTS[unit][cycle]
    frame_note = (
        "Start from the first image and return seamlessly to the identical second image at the end of the clip. "
        if pin_end
        else "Start directly from the provided image and keep continuous motion through the end of the clip. "
    )
    return f"{frame_note}{clause} {FACING_LOCK_SE} {TECHNICAL_TAIL_PAINTERLY}"


def extract_video_from_interaction(data: dict) -> Optional[dict]:
    """Locate the generated video item inside an Interactions API response payload."""
    # Check top-level outputs / steps / output_video shapes.
    candidates: List[dict] = []
    for key in ("outputs", "steps"):
        items = data.get(key)
        if isinstance(items, list):
            for item in items:
                if not isinstance(item, dict):
                    continue
                if item.get("type") == "video":
                    candidates.append(item)
                content = item.get("content")
                if isinstance(content, list):
                    for part in content:
                        if isinstance(part, dict) and part.get("type") == "video":
                            candidates.append(part)
                elif isinstance(content, dict) and content.get("type") == "video":
                    candidates.append(content)
    return candidates[-1] if candidates else None


def generate_clip(
    model: str,
    unit: str,
    cycle: str,
    keyframe_path: str,
    out_path: str,
    duration_sec: int = 3,
    resolution: str = "720p",
    aspect_ratio: str = "16:9",
    pin_end: bool = False,
    seed: Optional[int] = None,
    dry_run: bool = False,
) -> dict:
    prompt = build_prompt(unit, cycle, pin_end=pin_end)
    if dry_run:
        return {
            "model": model,
            "endpoint": f"{API_BASE}/interactions",
            "unit": unit,
            "cycle": cycle,
            "out_path": out_path,
            "pin_end": pin_end,
            "response_format": {
                "type": "video",
                "delivery": "uri",
                "duration": f"{duration_sec}s",
                "resolution": resolution,
                "aspect_ratio": aspect_ratio,
            },
            "prompt": prompt,
        }

    img_bytes = pad_keyframe_to_aspect(keyframe_path, aspect=aspect_ratio)
    img_b64 = base64.b64encode(img_bytes).decode("ascii")
    img_part = {"type": "image", "data": img_b64, "mime_type": "image/png"}
    inputs: List[dict] = [img_part, img_part, {"type": "text", "text": prompt}] if pin_end else [img_part, {"type": "text", "text": prompt}]

    payload: dict = {
        "model": model,
        "input": inputs,
        "response_format": {
            "type": "video",
            "delivery": "uri",
            "duration": f"{duration_sec}s",
            "resolution": resolution,
            "aspect_ratio": aspect_ratio,
        },
        "background": True,
        "store": True,
    }
    if seed is not None:
        payload["generation_config"] = {"seed": seed}

    created = json.loads(api_request("POST", f"{API_BASE}/interactions", payload))
    interaction_id = created.get("id")
    if not interaction_id:
        raise RuntimeError(f"Unexpected Interactions response: {json.dumps(created)[:500]}")
    print(f"[{unit}/{cycle}] interaction {interaction_id} started (status={created.get('status')})", flush=True)

    state = created
    while state.get("status") not in ("completed", "failed", "cancelled"):
        time.sleep(6)
        state = json.loads(api_request("GET", f"{API_BASE}/interactions/{interaction_id}"))
        print(f"[{unit}/{cycle}] status={state.get('status')}", flush=True)

    if state.get("status") != "completed":
        raise RuntimeError(f"Interaction {interaction_id} ended with status={state.get('status')}: {json.dumps(state)[:600]}")

    vid = extract_video_from_interaction(state)
    if not vid:
        raise RuntimeError(f"No video output found in interaction {interaction_id}: {json.dumps(state)[:600]}")

    os.makedirs(os.path.dirname(os.path.abspath(out_path)), exist_ok=True)
    if vid.get("data"):
        raw_mp4 = base64.b64decode(vid["data"])
    elif vid.get("uri"):
        raw_mp4 = api_request("GET", vid["uri"])
    else:
        raise RuntimeError(f"Video item missing data/uri: {list(vid.keys())}")

    with open(out_path, "wb") as fh:
        fh.write(raw_mp4)
    return {
        "model": model,
        "interaction_id": interaction_id,
        "unit": unit,
        "cycle": cycle,
        "out_path": out_path,
        "bytes": len(raw_mp4),
    }


def main() -> int:
    p = argparse.ArgumentParser(description="Generate unit animation clips via Gemini Omni 1.2 Flash Interactions API")
    p.add_argument("--model", default=DEFAULT_MODEL, help=f"Model ID (default: {DEFAULT_MODEL})")
    p.add_argument("--unit", choices=sorted(UNIT_PROMPTS), default="spearman")
    p.add_argument("--keyframe", required=True, help="960x960 #FF00FF reframed keyframe PNG")
    p.add_argument("--out-dir", required=True, help="Directory for output MP4 clips")
    p.add_argument("--cycles", nargs="+", choices=["idle", "move", "attack"], default=["idle", "move", "attack"])
    p.add_argument("--duration", type=int, default=3, help="Clip duration in seconds (3-10 for first/last frame)")
    p.add_argument("--resolution", choices=["360p", "720p", "1080p", "4k"], default="720p")
    p.add_argument("--aspect", choices=["16:9", "9:16"], default="16:9")
    p.add_argument("--seed", type=int, default=42)
    p.add_argument("--dry-run", action="store_true")
    args = p.parse_args()

    results = []
    for cycle in args.cycles:
        pin_end = cycle in ("idle", "attack")
        out_path = os.path.join(args.out_dir, f"{args.unit}_se_{cycle}.mp4")
        res = generate_clip(
            model=args.model,
            unit=args.unit,
            cycle=cycle,
            keyframe_path=args.keyframe,
            out_path=out_path,
            duration_sec=args.duration,
            resolution=args.resolution,
            aspect_ratio=args.aspect,
            pin_end=pin_end,
            seed=args.seed,
            dry_run=args.dry_run,
        )
        results.append(res)
    print(json.dumps(results, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
