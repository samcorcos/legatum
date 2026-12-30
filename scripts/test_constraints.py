#!/usr/bin/env python3
"""Checks how tools/ops/constraints.py cuts the time before the final push."""
import sys
import unittest
from datetime import datetime, timedelta, timezone
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools/ops"))
import constraints as c

START = datetime(2026, 1, 1, tzinfo=timezone.utc)
FAIL = f"Legatum review: chatgpt at {'a' * 40}\npeer: FAIL\n\nA finding."


def at(hour):
    return START + timedelta(hours=hour)


def stamp(hour):
    return at(hour).strftime("%Y-%m-%dT%H:%M:%SZ")


def cut(commits, final, ready=0, comments=()):
    """`commits` are (hour pushed or None, number of parents); `comments` are (hour, body, login)."""
    nodes = [{"commit": {"oid": str(i), "parents": {"totalCount": parents},
                         "checkSuites": {"nodes": [] if hour is None else [{"createdAt": stamp(hour)}]}}}
             for i, (hour, parents) in enumerate(commits)]
    return c.before_final_push(at(0), at(final), {
        "headRefOid": str(len(commits) - 1), "history": {"nodes": nodes},
        "timelineItems": {"nodes": [{"createdAt": stamp(ready)}] if ready else []},
        "comments": {"nodes": [{"createdAt": stamp(h), "body": b, "author": {"login": who}} for h, b, who in comments]}})


class Cut(unittest.TestCase):
    def test_only_the_time_after_a_failed_review_is_charged_to_it(self):
        self.assertEqual(cut([(0, 1), (10, 1)], 10, comments=[(9, FAIL, "samcorcos")]),
                         {"draft": 0, "after_fail": 1, "merge_push": 0, "other_push": 9})

    def test_only_verdicts_the_gate_accepts_count(self):
        for body, who in ((FAIL.replace("peer:", "not-a-role:"), "samcorcos"), (FAIL, "stranger"),
                          ("An example:\npeer: FAIL\n\nText", "samcorcos")):
            self.assertEqual(cut([(0, 1), (10, 1)], 10, comments=[(9, body, who)])["after_fail"], 0, body)

    def test_a_merge_counts_for_the_push_it_went_out_with(self):
        self.assertEqual(cut([(0, 1), (3, 1), (None, 2), (9, 1), (11, 1)], 11, ready=1),
                         {"draft": 1, "after_fail": 0, "merge_push": 6, "other_push": 4})


if __name__ == "__main__":
    unittest.main()
