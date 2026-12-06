#!/usr/bin/env python3
"""Generate Image-to-Video (I2V) treadmill clips for Legatum unit sprites via the Gemini / Veo API.

Usage:
  python3 tools/art/generate-unit-clips.py --list-models
  python3 tools/art/generate-unit-clips.py --unit spearman --keyframe path/to/960.png --out-dir /tmp/clips --dry-run
  python3 tools/art/generate-unit-clips.py --unit spearman --keyframe path/to/960.png --out-dir /tmp/clips --cycles idle move attack

Uses $GEMINI_API_KEY against generativelanguage.googleapis.com (never prints or logs the key).
Raw MP4 clips stay out of git (write them to a scratch/tmp dir or upload to R2 per sources-manifest.json).
"""
from __future__ import annotations

import argparse
import base64
import json
import os
import sys
import time
import urllib.error
import urllib.request
from typing import Dict, List, Optional

API_BASE = "https://generativelanguage.googleapis.com/v1beta"

TECHNICAL_TAIL_PAINTERLY = (
    "Stays centred on the same spot and does not travel across the frame. "
    "Locked static camera, flat solid magenta (#FF00FF) background with no glow or light on it, "
    "no ground shadow, refined hand-painted historical miniature style matching the exact colours, "
    "brushwork, armour and proportions of the first frame."
)

FACING_LOCK_SE = (
    "Always faces diagonally toward the bottom-right corner of the frame "
    "(oblique three-quarter front view from slightly above, keeping the exact angle of the first frame), "
    "never turning into a flat side profile."
)

NEGATIVE_BASE = (
    "camera movement, zoom, pan, travelling across the frame, ground shadow, drop shadow, "
    "glowing halo around the character, light spill on the background, background colour change, "
    "extra characters, blur, motion blur smear, 3D CGI render, modern clothing, text, watermark"
)

UNIT_PROMPTS: Dict[str, Dict[str, str]] = {
    "spearman": {
        "idle": (
            "Stands idle in place, a subtle calm breathing loop: chest rises and falls slightly, "
            "shield and spear shift a fraction, cloak hem settles gently. Both feet stay firmly planted."
        ),
        "move": (
            "Game sprite animation on a treadmill: the ancient bronze-armoured spearman immediately "
            "marches in place and keeps marching for the whole clip, a steady rhythmic heel-to-toe stride, "
            "shield held steady across the body, upright spear bobbing slightly with each step, "
            "red cloak swaying naturally."
        ),
        "attack": (
            "Performs one crisp forward spear thrust toward the bottom-right, bracing behind the bronze "
            "shield, then smoothly withdraws back to the exact starting ready pose. "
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
            "at a steady rhythmic pace for the whole clip, all four legs cycling naturally in a smooth four-beat gait, "
            "mane and tail flowing, rider balanced smoothly in the saddle with composite bow steady."
        ),
        "attack": (
            "From the saddle, draws the composite bowstring smoothly back, looses one arrow diagonally along the "
            "facing direction (never aiming sideways), and returns cleanly to the exact starting ready pose. "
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
            "the wheeled brass field cannon as the carriage rolls forward at a slow, steady march pace, "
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


def api_request(method: str, url: str, body: Optional[dict] = None) -> bytes:
    headers = {"x-goog-api-key": api_key()}
    data = None
    if body is not None:
        headers["Content-Type"] = "application/json"
        data = json.dumps(body).encode("utf-8")
    req = urllib.request.Request(url, data=data, headers=headers, method=method)
    try:
        with urllib.request.urlopen(req, timeout=120) as resp:
            return resp.read()
    except urllib.error.HTTPError as err:
        detail = err.read().decode("utf-8", errors="replace")[:600]
        raise RuntimeError(f"HTTP {err.code} from {url}: {detail}") from err


def list_video_models() -> List[dict]:
    raw = api_request("GET", f"{API_BASE}/models?pageSize=200")
    models = json.loads(raw).get("models", [])
    return [
        {
            "name": m.get("name"),
            "displayName": m.get("displayName"),
            "supportedGenerationMethods": m.get("supportedGenerationMethods", []),
        }
        for m in models
        if "veo" in (m.get("name") or "").lower()
        or "predictLongRunning" in (m.get("supportedGenerationMethods") or [])
    ]


def pick_default_model() -> str:
    models = list_video_models()
    preferred = [
        "models/veo-3.1-generate-preview",
        "models/veo-3.1-fast-generate-preview",
        "models/veo-3.0-generate-001",
        "models/veo-2.0-generate-001",
    ]
    names = {m["name"] for m in models}
    for p in preferred:
        if p in names:
            return p
    if models:
        return models[0]["name"]
    raise RuntimeError("No Veo / predictLongRunning video models found for this GEMINI_API_KEY.")


def build_prompt(unit: str, cycle: str) -> tuple[str, str]:
    clause = UNIT_PROMPTS[unit][cycle]
    prompt = f"{clause} {FACING_LOCK_SE} {TECHNICAL_TAIL_PAINTERLY}"
    neg = NEGATIVE_BASE
    if cycle == "move":
        neg += ", slowing down, stopping, standing still, turning to a side profile, turning to face the camera"
    elif cycle == "attack":
        neg += ", aiming sideways, weapon pointing wrong direction"
    return prompt, neg


def generate_clip(
    model: str,
    unit: str,
    cycle: str,
    keyframe_path: str,
    out_path: str,
    duration_sec: int = 4,
    aspect_ratio: str = "1:1",
    pin_end: bool = False,
    dry_run: bool = False,
) -> dict:
    prompt, neg = build_prompt(unit, cycle)
    with open(keyframe_path, "rb") as fh:
        img_b64 = base64.b64encode(fh.read()).decode("ascii")
    mime = "image/png" if keyframe_path.lower().endswith(".png") else "image/jpeg"

    instance: dict = {
        "prompt": prompt,
        "image": {"bytesBase64Encoded": img_b64, "mimeType": mime},
    }
    if pin_end:
        instance["lastFrame"] = {"bytesBase64Encoded": img_b64, "mimeType": mime}

    payload = {
        "instances": [instance],
        "parameters": {
            "aspectRatio": aspect_ratio,
            "durationSeconds": duration_sec,
            "negativePrompt": neg,
            "sampleCount": 1,
        },
    }
    if dry_run:
        summary = {
            "model": model,
            "unit": unit,
            "cycle": cycle,
            "out_path": out_path,
            "pin_end": pin_end,
            "durationSeconds": duration_sec,
            "aspectRatio": aspect_ratio,
            "prompt": prompt,
            "negativePrompt": neg,
        }
        return summary

    url = f"{API_BASE}/{model}:predictLongRunning"
    op = json.loads(api_request("POST", url, payload))
    op_name = op.get("name")
    if not op_name:
        raise RuntimeError(f"Unexpected response from {url}: {json.dumps(op)[:400]}")

    print(f"[{unit}/{cycle}] started operation {op_name}", flush=True)
    while not op.get("done"):
        time.sleep(8)
        op = json.loads(api_request("GET", f"{API_BASE}/{op_name}"))
        if "error" in op:
            raise RuntimeError(f"Operation failed: {json.dumps(op['error'])}")

    resp = op.get("response", {})
    samples = (
        resp.get("generateVideoResponse", {}).get("generatedSamples")
        or resp.get("videos")
        or []
    )
    if not samples:
        raise RuntimeError(f"No video samples returned: {json.dumps(resp)[:500]}")

    sample = samples[0]
    video = sample.get("video", sample)
    os.makedirs(os.path.dirname(os.path.abspath(out_path)), exist_ok=True)
    if "bytesBase64Encoded" in video:
        raw_mp4 = base64.b64decode(video["bytesBase64Encoded"])
    elif "uri" in video:
        raw_mp4 = api_request("GET", video["uri"])
    else:
        raise RuntimeError(f"Unrecognized video payload keys: {list(video.keys())}")

    with open(out_path, "wb") as fh:
        fh.write(raw_mp4)
    return {"model": model, "unit": unit, "cycle": cycle, "out_path": out_path, "bytes": len(raw_mp4)}


def main() -> int:
    p = argparse.ArgumentParser(description="Generate unit animation clips via Gemini / Veo I2V")
    p.add_argument("--list-models", action="store_true", help="List available Veo/video models and exit")
    p.add_argument("--model", help="Explicit model name (default: auto-select best available Veo model)")
    p.add_argument("--unit", choices=sorted(UNIT_PROMPTS), default="spearman")
    p.add_argument("--keyframe", help="960x960 #FF00FF reframed keyframe PNG")
    p.add_argument("--out-dir", help="Directory for output MP4 clips")
    p.add_argument("--cycles", nargs="+", choices=["idle", "move", "attack"], default=["idle", "move", "attack"])
    p.add_argument("--duration", type=int, default=4, help="Clip duration in seconds (Veo supports 4/5/6/8)")
    p.add_argument("--aspect", default="1:1", help="Aspect ratio (1:1 or 16:9 if model restricts)")
    p.add_argument("--dry-run", action="store_true")
    args = p.parse_args()

    if args.list_models:
        print(json.dumps(list_video_models(), indent=2))
        return 0

    if not args.keyframe or not args.out_dir:
        p.error("--keyframe and --out-dir are required unless --list-models is set")

    model = args.model or ("models/veo-3.1-generate-preview" if args.dry_run else pick_default_model())
    results = []
    for cycle in args.cycles:
        pin_end = cycle in ("idle", "attack")
        out_path = os.path.join(args.out_dir, f"{args.unit}_se_{cycle}.mp4")
        res = generate_clip(
            model=model,
            unit=args.unit,
            cycle=cycle,
            keyframe_path=args.keyframe,
            out_path=out_path,
            duration_sec=args.duration,
            aspect_ratio=args.aspect,
            pin_end=pin_end,
            dry_run=args.dry_run,
        )
        results.append(res)
    print(json.dumps(results, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
