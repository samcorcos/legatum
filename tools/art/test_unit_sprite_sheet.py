#!/usr/bin/env python3
"""Unit tests for tools/art/unit-sprite-sheet.py."""
from __future__ import annotations

import importlib.util
import json
import math
import os
import shutil
import subprocess
import sys
import tempfile
import unittest

import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))


def load_module():
    spec = importlib.util.spec_from_file_location(
        "unit_sprite_sheet", os.path.join(HERE, "unit-sprite-sheet.py")
    )
    mod = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    sys.modules["unit_sprite_sheet"] = mod
    spec.loader.exec_module(mod)
    return mod


M = load_module()


def make_figure_frame(size: int, dx: int = 0, arm_ext: int = 0, bg=(255, 0, 255)) -> np.ndarray:
    """Draw a simple bronze-armoured stick-figure sprite on a magenta background."""
    img = np.empty((size, size, 3), dtype=np.uint8)
    img[:, :] = bg
    cx = size // 2 + dx
    foot_y = int(size * 0.82)
    h = int(size * 0.50)
    w = max(8, size // 12)
    # Bronze/gold torso
    img[foot_y - h : foot_y - h // 3, cx - w : cx + w] = (180, 140, 60)
    # Brown legs
    img[foot_y - h // 3 : foot_y, cx - w : cx - 2] = (120, 80, 40)
    img[foot_y - h // 3 : foot_y, cx + 2 : cx + w] = (120, 80, 40)
    # Spear / thrust arm (steel grey)
    spear_y = foot_y - int(h * 0.65)
    x1 = min(size - 2, cx + w + arm_ext + 14)
    img[spear_y - 3 : spear_y + 3, cx + w : x1] = (190, 195, 200)
    return img


class ShippedSheetTests(unittest.TestCase):
    """Checks on the committed painterly sheets."""

    # Guns and drones that roll back or fly out on the shot: their feet move by design.
    MOVING_SHOOTERS = {"field-cannon", "rocket-artillery", "drone-swarm"}

    def test_ranged_shooters_keep_their_feet_planted(self):
        # A shooter stands still while it fires: a frame whose feet sit elsewhere makes it jump on the map (archer frame 6).
        d = os.path.join(HERE, "..", "..", "app", "src", "assets", "units", "anim", "painterly")
        checked = 0
        for name in sorted(os.listdir(d)):
            if not name.endswith("-anim.json"):
                continue
            meta = json.load(open(os.path.join(d, name)))
            attack = meta["cycles"].get("attack")
            if not attack or attack.get("attackKind") != "ranged" or meta["slug"] in self.MOVING_SHOOTERS:
                continue
            cell, foot_y = meta["cell"][0], meta["pivot"][1]
            alpha = np.array(Image.open(os.path.join(d, attack["sheet"])).convert("RGBA"))[:, :, 3]
            for row in range(alpha.shape[0] // cell):
                feet = []
                for col in range(alpha.shape[1] // cell):
                    band = alpha[row * cell + foot_y - 8 : row * cell + foot_y + 1, col * cell : (col + 1) * cell] > 128
                    xs = np.nonzero(band)[1]
                    if len(xs):
                        feet.append(float(xs.mean()))
                jump = max((abs(a - b) for a, b in zip(feet, feet[1:])), default=0.0)
                self.assertLessEqual(jump, 5.0, f"{meta['slug']} attack row {row}: feet jump {jump:.1f} px between frames")
            checked += 1
        self.assertGreater(checked, 10)


class UnitSpriteSheetTests(unittest.TestCase):
    def test_chroma_key_strips_magenta_and_purple_shadow(self):
        frame = make_figure_frame(160)
        # Add a muted purple shadow strip near the feet.
        frame[128:136, 60:100] = (180, 70, 175)
        rgba = M.chroma_key_despill(frame)
        self.assertEqual(int(rgba[0, 0, 3]), 0)
        self.assertEqual(int(rgba[132, 80, 3]), 0)
        # Torso remains opaque and clean of magenta spill.
        self.assertEqual(int(rgba[80, 80, 3]), 255)
        self.assertLessEqual(M.count_residual_magenta(rgba), 15)

    def test_crop_padded_does_not_wrap(self):
        rgba = np.zeros((32, 32, 4), dtype=np.uint8)
        rgba[10:20, 10:20] = (200, 150, 80, 255)
        cropped = M.crop_padded(rgba, (-5, -5, 35, 35))
        self.assertEqual(cropped.shape, (40, 40, 4))
        self.assertEqual(int(cropped[0, 0, 3]), 0)
        self.assertEqual(int(cropped[15, 15, 3]), 255)

    def test_figure_width_accounts_for_the_widest_offset_from_the_pivot(self):
        idle = np.zeros((32, 32, 4), dtype=np.uint8)
        idle[8:18, 12:20, 3] = 255
        move = np.zeros_like(idle)
        move[8:18, 2:12, 3] = 255
        move[8, 31, 3] = 15
        self.assertEqual(M.figure_width_fraction([idle, move], 16), 0.875)

    def test_body_height_ignores_a_thin_spear_above_the_head(self):
        frame = np.zeros((128, 128, 4), dtype=np.uint8)
        frame[60:114, 56:72, 3] = 255  # body and head, 16 px wide
        frame[20:60, 70:72, 3] = 255  # 2 px spear shaft rising above the head
        self.assertAlmostEqual(M.body_height_fraction([frame], 114), round(54 / 128, 4))
        frame[52:60, 60:68, 3] = 255  # an 8 px crest on the helmet still counts as body
        self.assertAlmostEqual(M.body_height_fraction([frame], 114), round(62 / 128, 4))
        frame[90:92, 72:120, 3] = 255  # a 2 px pike held out to the right widens the figure but not the body
        self.assertGreater(M.figure_width_fraction([frame], 64), M.body_width_fraction([frame], 64))
        self.assertAlmostEqual(M.body_width_fraction([frame], 64), 16 / 128)

    def test_find_best_loop_recovers_synthetic_period(self):
        period = 16
        frames = []
        for i in range(48):
            phase = 2.0 * math.pi * (i % period) / period
            dx = int(round(math.sin(phase) * 6))
            arm = int(round(math.cos(phase) * 8))
            frames.append(M.chroma_key_despill(make_figure_frame(160, dx=dx, arm_ext=arm)))
        best, _ = M.find_best_loop(frames, src_fps=24.0, n_out=8, pmin_24=12, pmax_24=24, min_base=0.1)
        self.assertEqual(best.period, period)
        self.assertLess(best.score, 0.25)
        self.assertEqual(len(best.indices), 8)

    def test_find_attack_span_finds_peak_contact_frame(self):
        frames = []
        # Rest for 10 frames, thrust peaking at frame 18, recover by frame 28, rest to 40.
        for i in range(40):
            if 10 <= i <= 26:
                arm = int(round(24 * math.sin(math.pi * (i - 10) / 16.0)))
            else:
                arm = 0
            frames.append(M.chroma_key_despill(make_figure_frame(160, arm_ext=arm)))
        span = M.find_attack_span(frames, src_fps=24.0, n_out=8)
        self.assertIn(span.peak_src, (17, 18))
        self.assertGreaterEqual(span.contact_frame, 2)
        self.assertLessEqual(span.contact_frame, 5)
        self.assertEqual(len(span.indices), 8)

    def test_reframe_still_places_figure_at_58pct_and_feet_at_82pct(self):
        with tempfile.TemporaryDirectory() as tmp:
            src = os.path.join(tmp, "in.png")
            dst = os.path.join(tmp, "out.png")
            rgba = M.chroma_key_despill(make_figure_frame(200))
            Image.fromarray(rgba, mode="RGBA").save(src)
            res = M.reframe_still(src, dst, canvas_size=400, height_frac=0.58, feet_frac=0.82)
            self.assertAlmostEqual(res["figure_size"][1], 232, delta=2)
            self.assertAlmostEqual(res["feet_y"], 328, delta=2)
            self.assertLess(res["magenta_conflict_ratio"], 0.01)
            out_im = Image.open(dst)
            self.assertEqual(out_im.size, (400, 400))
            self.assertEqual(out_im.getpixel((0, 0)), (255, 0, 255))

    def test_quantize_pixel_mode_bounds_palette_and_adds_outline(self):
        fr = M.chroma_key_despill(make_figure_frame(160))
        out = M.quantize_pixel_mode({"move": [fr]}, pixel_height=64, cell_size=128, palette_colors=24)
        res = out["move"][0]
        self.assertEqual(res.shape, (128, 128, 4))
        opaque_colors = np.unique(res[res[..., 3] > 0, :3].reshape(-1, 3), axis=0)
        # Palette colors + darkened outline variants stay compact.
        self.assertLessEqual(len(opaque_colors), 52)

    @unittest.skipUnless(shutil.which("ffmpeg") and shutil.which("ffprobe"), "ffmpeg/ffprobe required")
    def test_cli_build_end_to_end_painterly_and_pixel(self):
        with tempfile.TemporaryDirectory() as tmp:
            move_mp4 = os.path.join(tmp, "move.mp4")
            atk_mp4 = os.path.join(tmp, "attack.mp4")

            def write_clip(path: str, frames: list[np.ndarray]):
                h, w, _ = frames[0].shape
                cmd = [
                    "ffmpeg",
                    "-y",
                    "-v",
                    "error",
                    "-f",
                    "rawvideo",
                    "-pix_fmt",
                    "rgb24",
                    "-s",
                    f"{w}x{h}",
                    "-r",
                    "24",
                    "-i",
                    "-",
                    "-c:v",
                    "libx264",
                    "-pix_fmt",
                    "yuv444p",
                    "-crf",
                    "0",
                    path,
                ]
                proc = subprocess.Popen(cmd, stdin=subprocess.PIPE)
                assert proc.stdin is not None
                for fr in frames:
                    proc.stdin.write(fr.tobytes())
                proc.stdin.close()
                self.assertEqual(proc.wait(), 0)

            move_frames = [
                make_figure_frame(160, dx=int(round(math.sin(2 * math.pi * (i % 16) / 16) * 6)))
                for i in range(48)
            ]
            atk_frames = [
                make_figure_frame(
                    160,
                    arm_ext=int(round(20 * math.sin(math.pi * (i - 8) / 16.0))) if 8 <= i <= 24 else 0,
                )
                for i in range(36)
            ]
            write_clip(move_mp4, move_frames)
            write_clip(atk_mp4, atk_frames)

            for mode in ("painterly", "pixel"):
                out_dir = os.path.join(tmp, f"out-{mode}")
                rc = M.main(
                    [
                        "build",
                        "--slug",
                        "spearman",
                        "--mode",
                        mode,
                        "--cell",
                        "128",
                        "--work-size",
                        "160",
                        "--clip",
                        f"move={move_mp4}",
                        "--clip",
                        f"attack={atk_mp4}",
                        "--out-dir",
                        out_dir,
                        "--format",
                        "webp",
                    ]
                )
                self.assertEqual(rc, 0)
                with open(os.path.join(out_dir, "spearman-anim.json"), encoding="utf-8") as fh:
                    meta = json.load(fh)
                self.assertEqual(meta["slug"], "spearman")
                self.assertEqual(meta["mode"], mode)
                self.assertEqual(meta["cell"], [128, 128])
                self.assertEqual(meta["facings"], ["se", "sw"])
                self.assertIn("contactFrame", meta["cycles"]["attack"])
                with Image.open(os.path.join(out_dir, "spearman-move-sheet.webp")) as sheet:
                    self.assertEqual(sheet.size, (128 * 8, 128 * 2))
                    if mode == "painterly":
                        cells = [
                            np.asarray(sheet.crop((x, y, x + 128, y + 128)))
                            for y in range(0, sheet.height, 128)
                            for x in range(0, sheet.width, 128)
                        ]
                        self.assertEqual(meta["figureWidthFrac"], M.figure_width_fraction(cells, meta["pivot"][0]))
                        self.assertGreater(meta["bodyHeightFrac"], 0)
                        self.assertLessEqual(meta["bodyWidthFrac"], meta["figureWidthFrac"])
                    else:
                        self.assertNotIn("figureWidthFrac", meta)
                        self.assertNotIn("bodyHeightFrac", meta)
                        self.assertNotIn("bodyWidthFrac", meta)

    def test_square_pad_force_pad_keeps_uniform_scale_across_wing_content(self):
        # 320x180 landscape frame: center figure inside 180x180, second frame adds a wing puff.
        clean = np.full((180, 320, 3), (255, 0, 255), dtype=np.uint8)
        clean[40:140, 140:180] = (180, 140, 60)
        with_puff = clean.copy()
        with_puff[70:110, 270:310] = (230, 230, 230)

        a = M.square_pad_and_resize_rgb(clean, work_size=160, force_pad=True)
        b = M.square_pad_and_resize_rgb(with_puff, work_size=160, force_pad=True)
        h_a = M.foot_anchor(M.chroma_key_despill(a))[2]
        h_b = M.foot_anchor(M.chroma_key_despill(b))[2]
        self.assertEqual(h_a, h_b)

    def test_tall_narrow_figure_does_not_clip_top_edge(self):
        with tempfile.TemporaryDirectory() as tmp:
            frames = []
            for k in range(24):
                img = np.full((160, 160, 3), (255, 0, 255), dtype=np.uint8)
                bob = int(round(2 * np.sin(2 * np.pi * k / 12.0)))
                img[20 + bob : 140 + bob, 66:94] = (170, 130, 90)
                frames.append(img)
            clip_path = os.path.join(tmp, "tall.mp4")
            cmd = [
                "ffmpeg",
                "-y",
                "-loglevel",
                "error",
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgb24",
                "-s",
                "160x160",
                "-r",
                "24",
                "-i",
                "-",
                "-c:v",
                "libx264",
                "-pix_fmt",
                "yuv444p",
                "-crf",
                "0",
                clip_path,
            ]
            proc = subprocess.Popen(cmd, stdin=subprocess.PIPE)
            assert proc.stdin is not None
            for fr in frames:
                proc.stdin.write(fr.tobytes())
            proc.stdin.close()
            self.assertEqual(proc.wait(), 0)
            out_dir = os.path.join(tmp, "out")
            rc = M.main(
                [
                    "build",
                    "--slug",
                    "settler",
                    "--mode",
                    "painterly",
                    "--cell",
                    "128",
                    "--work-size",
                    "160",
                    "--clip",
                    f"idle={clip_path}",
                    "--out-dir",
                    out_dir,
                    "--format",
                    "webp",
                ]
            )
            self.assertEqual(rc, 0)
            with Image.open(os.path.join(out_dir, "settler-idle-sheet.webp")) as im:
                sheet = np.asarray(im.convert("RGBA"))
            # Top row of each SE cell must remain transparent so tall figures never clip their heads.
            self.assertEqual(int(sheet[0, :, 3].max()), 0)


if __name__ == "__main__":
    unittest.main()
