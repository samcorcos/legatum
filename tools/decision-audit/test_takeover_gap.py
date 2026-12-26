import tempfile
import unittest
from pathlib import Path
from unittest import mock

import takeover_gap


class RunLocalArtifactTest(unittest.TestCase):
    def test_preserves_unrelated_root_and_sibling_files(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / "repo"
            root.mkdir()
            unrelated_root_dir = root / "takeover-curve"
            unrelated_root_dir.mkdir()
            root_sentinel = unrelated_root_dir / "keep-root.txt"
            root_sentinel.write_text("root-sentinel")

            work = root / ".takeover-gap-run1"
            src = work / "takeover-curve"

            out_curve = Path(tmp) / "out" / "curve"
            out_curve.mkdir(parents=True)
            sibling_sentinel = out_curve / "keep-sibling.txt"
            sibling_sentinel.write_text("sibling-sentinel")
            dst = out_curve / "takeover-curve"

            with mock.patch.object(takeover_gap, "ROOT", root):
                takeover_gap.run_local_artifact(
                    f"printf 'generated' > {takeover_gap.q(src / 'runs.jsonl')}",
                    src,
                    dst,
                )

            self.assertTrue(root_sentinel.exists())
            self.assertEqual(root_sentinel.read_text(), "root-sentinel")
            self.assertTrue(sibling_sentinel.exists())
            self.assertEqual(sibling_sentinel.read_text(), "sibling-sentinel")
            self.assertEqual((dst / "runs.jsonl").read_text(), "generated")
            self.assertFalse((dst / "keep-root.txt").exists())

    def test_refuses_occupied_destination_without_deleting_sentinel(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / "repo"
            root.mkdir()
            src = root / ".takeover-gap-run2" / "takeover-trace"
            dst = Path(tmp) / "out" / "trace" / "takeover-trace"
            dst.mkdir(parents=True)
            existing_sentinel = dst / "existing.txt"
            existing_sentinel.write_text("do-not-delete")

            with mock.patch.object(takeover_gap, "ROOT", root):
                with self.assertRaises(FileExistsError):
                    takeover_gap.run_local_artifact(
                        f"printf 'new' > {takeover_gap.q(src / 'runs.jsonl')}",
                        src,
                        dst,
                    )

            self.assertTrue(existing_sentinel.exists())
            self.assertEqual(existing_sentinel.read_text(), "do-not-delete")
            self.assertFalse((dst / "runs.jsonl").exists())

    def test_concurrent_runs_use_isolated_sources(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / "repo"
            root.mkdir()
            src_a = root / ".takeover-gap-a" / "takeover-curve"
            src_b = root / ".takeover-gap-b" / "takeover-curve"
            dst_a = Path(tmp) / "out-a" / "curve" / "takeover-curve"
            dst_b = Path(tmp) / "out-b" / "curve" / "takeover-curve"

            with mock.patch.object(takeover_gap, "ROOT", root):
                takeover_gap.run_local_artifact(
                    f"printf 'run-a' > {takeover_gap.q(src_a / 'runs.jsonl')}",
                    src_a,
                    dst_a,
                )
                takeover_gap.run_local_artifact(
                    f"printf 'run-b' > {takeover_gap.q(src_b / 'runs.jsonl')}",
                    src_b,
                    dst_b,
                )

            self.assertEqual((dst_a / "runs.jsonl").read_text(), "run-a")
            self.assertEqual((dst_b / "runs.jsonl").read_text(), "run-b")


if __name__ == "__main__":
    unittest.main()
