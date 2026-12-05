#!/usr/bin/env python3
"""Unit tests for tools/gates/kanban_sync.py."""

from __future__ import annotations

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import kanban_sync  # noqa: E402


class ClassifyColumnTest(unittest.TestCase):
    def test_skips_budget_board(self) -> None:
        self.assertIsNone(kanban_sync.classify_column("open", ["budget-board"]))
        self.assertIsNone(
            kanban_sync.classify_column("open", ["Budget-Board", "lane:docs"])
        )

    def test_closed_and_merged_go_to_done(self) -> None:
        self.assertEqual(kanban_sync.classify_column("closed", ["claimed:gemini"]), "Done")
        self.assertEqual(
            kanban_sync.classify_column("MERGED", ["needs-review"], is_pr=True),
            "Done",
        )

    def test_needs_human_and_needs_info_win_precedence(self) -> None:
        self.assertEqual(
            kanban_sync.classify_column(
                "open", ["needs-review", "needs-human"], is_pr=True
            ),
            "Needs Human",
        )
        self.assertEqual(
            kanban_sync.classify_column("open", ["claimed:claude", "needs-info"]),
            "Needs Human",
        )

    def test_peer_review_labels(self) -> None:
        self.assertEqual(
            kanban_sync.classify_column("open", ["needs-review", "author:gemini"], is_pr=True),
            "Peer Review",
        )
        self.assertEqual(
            kanban_sync.classify_column("open", ["reviewing:claude"], is_pr=True),
            "Peer Review",
        )
        self.assertEqual(
            kanban_sync.classify_column("open", ["changes-requested"], is_pr=True),
            "Peer Review",
        )

    def test_design_review_labels(self) -> None:
        self.assertEqual(
            kanban_sync.classify_column("open", ["needs-design-review", "lane:core"]),
            "Design Review",
        )
        self.assertEqual(
            kanban_sync.classify_column(
                "open", ["design-review:fable", "claimed:gemini"]
            ),
            "Design Review",
        )

    def test_in_progress_labels_and_draft_pr(self) -> None:
        self.assertEqual(
            kanban_sync.classify_column("open", ["claimed:gemini", "lane:ai"]),
            "In Progress",
        )
        self.assertEqual(
            kanban_sync.classify_column("open", ["status:handoff", "lane:ui"]),
            "In Progress",
        )
        self.assertEqual(
            kanban_sync.classify_column("open", ["author:gemini"], is_pr=True, is_draft=True),
            "In Progress",
        )
        self.assertEqual(
            kanban_sync.classify_column("open", ["author:claude"], is_pr=True, is_draft=False),
            "In Progress",
        )

    def test_ready_and_triage(self) -> None:
        self.assertEqual(
            kanban_sync.classify_column("open", ["agent:ready", "lane:core"]),
            "Ready",
        )
        self.assertEqual(
            kanban_sync.classify_column("open", ["lane:docs"]),
            "Triage",
        )
        self.assertEqual(kanban_sync.classify_column("open", []), "Triage")


class ExtractEventItemTest(unittest.TestCase):
    def test_issue_event(self) -> None:
        item = kanban_sync.extract_event_item(
            "issues",
            {
                "issue": {
                    "node_id": "I_abc",
                    "number": 911,
                    "state": "open",
                    "labels": [{"name": "claimed:gemini"}],
                }
            },
        )
        self.assertEqual(
            item,
            {
                "node_id": "I_abc",
                "number": 911,
                "state": "open",
                "is_pr": False,
                "is_draft": False,
                "labels": ["claimed:gemini"],
            },
        )

    def test_pr_merged_event(self) -> None:
        item = kanban_sync.extract_event_item(
            "pull_request_target",
            {
                "pull_request": {
                    "node_id": "PR_xyz",
                    "number": 912,
                    "state": "closed",
                    "merged": True,
                    "draft": False,
                    "labels": [{"name": "needs-review"}],
                }
            },
        )
        self.assertIsNotNone(item)
        assert item is not None
        self.assertEqual(item["state"], "MERGED")
        self.assertEqual(
            kanban_sync.classify_column(
                item["state"], item["labels"], is_pr=item["is_pr"], is_draft=item["is_draft"]
            ),
            "Done",
        )


if __name__ == "__main__":
    unittest.main()
