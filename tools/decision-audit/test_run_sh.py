import json
import os
import shutil
import stat
import subprocess
import tempfile
import unittest
from pathlib import Path

RUN_SH = Path(__file__).resolve().parent / "run.sh"


def _make_executable(path: Path, text: str) -> None:
    path.write_text(text)
    path.chmod(path.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)


def _setup_fake_repo(root: Path) -> None:
    (root / "tools" / "decision-audit").mkdir(parents=True)
    (root / "tools" / "sim").mkdir(parents=True)
    (root / "target" / "release" / "examples").mkdir(parents=True)
    shutil.copy2(RUN_SH, root / "tools" / "decision-audit" / "run.sh")

    (root / "tools" / "decision-audit" / "build_tape.py").write_text(
        "import json, pathlib, sys\n"
        "d = pathlib.Path(sys.argv[1])\n"
        "d.mkdir(parents=True, exist_ok=True)\n"
        "(d / 'tape.json').write_text('{}')\n"
        "(d / 'tape-info.json').write_text(json.dumps({'saves': [{'engine_commit': 'deadbeef'}]}))\n"
    )
    (root / "tools" / "decision-audit" / "report.py").write_text(
        "import sys\n"
        "print('# Stub report for', sys.argv[1])\n"
    )
    _make_executable(
        root / "tools" / "sim" / "build-slot.sh",
        "#!/usr/bin/env bash\nexit 0\n",
    )
    _make_executable(
        root / "target" / "release" / "examples" / "decision_audit",
        "#!/usr/bin/env python3\n"
        "import pathlib, sys, time\n"
        "args = sys.argv[1:]\n"
        "out = pathlib.Path(args[args.index('--out') + 1])\n"
        "out.mkdir(parents=True, exist_ok=True)\n"
        "ship_payload = ''\n"
        "if '--alt' in args:\n"
        "    ref = args[args.index('--alt') + 1].split(':', 1)[1]\n"
        "    ship_payload = pathlib.Path(ref).read_text()\n"
        "if '--sleep' in args:\n"
        "    time.sleep(float(args[args.index('--sleep') + 1]))\n"
        "(out / 'diff.jsonl').write_text(ship_payload or 'ok')\n"
    )


class RunShIsolationTest(unittest.TestCase):
    def test_engine_here_preserves_checkout_sentinels_and_ship_files(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / "repo"
            _setup_fake_repo(root)

            (root / "audit-in").mkdir()
            (root / "audit-out").mkdir()
            in_sentinel = root / "audit-in" / "keep-in.txt"
            out_sentinel = root / "audit-out" / "sentinel.txt"
            in_sentinel.write_text("checkout-in")
            out_sentinel.write_text("checkout-out")

            ship_file = Path(tmp) / "candidate.json"
            ship_file.write_text('{"gene": 42}')
            save_file = Path(tmp) / "game.legatum"
            save_file.write_text("{}")

            out = Path(tmp) / "report"
            out.mkdir()
            dest_sentinel = out / "sentinel.txt"
            dest_sentinel.write_text("destination")

            env = {k: v for k, v in os.environ.items() if k != "CARGO_TARGET_DIR"}
            res = subprocess.run(
                [
                    "bash",
                    str(root / "tools" / "decision-audit" / "run.sh"),
                    "--out",
                    str(out),
                    "--engine",
                    "here",
                    "--ship",
                    str(ship_file),
                    str(save_file),
                    "--",
                    "--alt",
                    "params:audit-in/candidate.json",
                ],
                env=env,
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(res.returncode, 0, msg=res.stderr)
            self.assertEqual(in_sentinel.read_text(), "checkout-in")
            self.assertEqual(out_sentinel.read_text(), "checkout-out")
            self.assertEqual(dest_sentinel.read_text(), "destination")
            self.assertEqual((out / "diff.jsonl").read_text(), '{"gene": 42}')
            self.assertTrue((out / "tape-info.json").exists())
            self.assertIn("# Stub report", (out / "report.md").read_text())

    def test_engine_here_refuses_destination_collision(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / "repo"
            _setup_fake_repo(root)

            save_file = Path(tmp) / "game.legatum"
            save_file.write_text("{}")
            out = Path(tmp) / "report"
            out.mkdir()
            existing = out / "diff.jsonl"
            existing.write_text("do-not-overwrite")

            env = {k: v for k, v in os.environ.items() if k != "CARGO_TARGET_DIR"}
            res = subprocess.run(
                [
                    "bash",
                    str(root / "tools" / "decision-audit" / "run.sh"),
                    "--out",
                    str(out),
                    "--engine",
                    "here",
                    str(save_file),
                ],
                env=env,
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertNotEqual(res.returncode, 0)
            self.assertIn("refusing to overwrite", res.stderr)
            self.assertEqual(existing.read_text(), "do-not-overwrite")
            self.assertFalse((out / "tape-info.json").exists())

    def test_engine_here_concurrent_runs_isolated(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / "repo"
            _setup_fake_repo(root)

            save_file = Path(tmp) / "game.legatum"
            save_file.write_text("{}")
            ship_a = Path(tmp) / "a.json"
            ship_b = Path(tmp) / "b.json"
            ship_a.write_text("payload-a")
            ship_b.write_text("payload-b")
            out_a = Path(tmp) / "out-a"
            out_b = Path(tmp) / "out-b"

            env = {k: v for k, v in os.environ.items() if k != "CARGO_TARGET_DIR"}
            p_a = subprocess.Popen(
                [
                    "bash",
                    str(root / "tools" / "decision-audit" / "run.sh"),
                    "--out",
                    str(out_a),
                    "--engine",
                    "here",
                    "--ship",
                    str(ship_a),
                    str(save_file),
                    "--",
                    "--alt",
                    "params:audit-in/a.json",
                    "--sleep",
                    "0.2",
                ],
                env=env,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                text=True,
            )
            p_b = subprocess.Popen(
                [
                    "bash",
                    str(root / "tools" / "decision-audit" / "run.sh"),
                    "--out",
                    str(out_b),
                    "--engine",
                    "here",
                    "--ship",
                    str(ship_b),
                    str(save_file),
                    "--",
                    "--alt",
                    "params:audit-in/b.json",
                    "--sleep",
                    "0.2",
                ],
                env=env,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                text=True,
            )
            _, err_a = p_a.communicate()
            _, err_b = p_b.communicate()
            self.assertEqual(p_a.returncode, 0, msg=err_a)
            self.assertEqual(p_b.returncode, 0, msg=err_b)
            self.assertEqual((out_a / "diff.jsonl").read_text(), "payload-a")
            self.assertEqual((out_b / "diff.jsonl").read_text(), "payload-b")
            self.assertFalse((root / "audit-in").exists())
            self.assertFalse((root / "audit-out").exists())

    def test_engine_here_shared_out_race_allows_only_one_writer(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / "repo"
            _setup_fake_repo(root)

            save_file = Path(tmp) / "game.legatum"
            save_file.write_text("{}")
            ship_a = Path(tmp) / "a.json"
            ship_b = Path(tmp) / "b.json"
            ship_a.write_text("payload-a")
            ship_b.write_text("payload-b")
            shared_out = Path(tmp) / "shared-out"
            shared_out.mkdir()

            env = {k: v for k, v in os.environ.items() if k != "CARGO_TARGET_DIR"}
            procs = []
            for ship in (ship_a, ship_b):
                procs.append(
                    subprocess.Popen(
                        [
                            "bash",
                            str(root / "tools" / "decision-audit" / "run.sh"),
                            "--out",
                            str(shared_out),
                            "--engine",
                            "here",
                            "--ship",
                            str(ship),
                            str(save_file),
                            "--",
                            "--alt",
                            f"params:audit-in/{ship.name}",
                            "--sleep",
                            "0.3",
                        ],
                        env=env,
                        stdout=subprocess.PIPE,
                        stderr=subprocess.PIPE,
                        text=True,
                    )
                )
            results = [(p.communicate(), p.returncode) for p in procs]
            rc_a = results[0][1]
            rc_b = results[1][1]
            self.assertEqual(sorted([rc_a, rc_b])[0], 0, msg=results)
            self.assertNotEqual(sorted([rc_a, rc_b])[1], 0, msg=results)
            winner_payload = "payload-a" if rc_a == 0 else "payload-b"
            self.assertEqual((shared_out / "diff.jsonl").read_text(), winner_payload)
            self.assertTrue((shared_out / "tape-info.json").exists())
            self.assertIn("# Stub report", (shared_out / "report.md").read_text())
            self.assertFalse((shared_out / ".decision-audit.lock").exists())


if __name__ == "__main__":
    unittest.main()
