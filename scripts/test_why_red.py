#!/usr/bin/env python3
"""Tests for tools/ci/why_red.py: reading a log, sorting failures, and ranking merges."""
import contextlib
import io
import pathlib
import sys
import unittest
from unittest import mock

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent / "tools" / "ci"))
import why_red  # noqa: E402

A, B = ("e2e/a.spec.ts", "a"), ("e2e/b.spec.ts", "b")


def line(job, text):
    return f"{job}\tFull browser suite\t2027-01-01T22:05:52.0019811Z {text}"


def run(sha, *failed, whole=True):
    return {"sha": sha, "failed": set(failed), "whole": whole}


def kind(test, *runs, same=True):
    k, recovered, first, passed = why_red.standing(test, list(runs), lambda *_: same)
    return k + ("?" if recovered else ""), first["sha"], passed and passed["sha"]


class Log(unittest.TestCase):
    def test_reads_only_the_final_list(self):
        log = "\n".join([line("e2e (1 of 4)", "  1) [game] › e2e/x.spec.ts:5:1 › shown with its error "),
                         line("e2e (1 of 4)", "\x1b[31m  2 failed\x1b[39m"),
                         line("e2e (1 of 4)", "    [game] › e2e/a.spec.ts:5:1 › a ─────"),
                         line("e2e (1 of 4)", "    [game] › e2e/tour/c.spec.ts:56:3 › tour 1000x600 › c › d "),
                         line("e2e (1 of 4)", "  94 skipped"),
                         line("e2e (2 of 4)", "The runner has received a shutdown signal.")])
        self.assertEqual(why_red.failures(log), {"e2e (1 of 4)": {A, ("e2e/tour/c.spec.ts", "tour 1000x600 › c › d")}, "e2e (2 of 4)": set()})


class Standing(unittest.TestCase):
    def test_new(self):
        self.assertEqual(kind(A, run("3", A), run("2", B), run("1")), ("new", "3", "2"))

    def test_already_red_names_where_it_began(self):
        self.assertEqual(kind(A, run("3", A), run("2", A), run("1")), ("already red", "2", "1"))

    def test_unknown_without_a_run_it_passed_in(self):
        self.assertEqual(kind(A, run("2", A), run("1", A)), ("unknown", "1", None))
        self.assertEqual(kind(A, run("2", A), run("1", whole=False)), ("unknown", "2", None))

    def test_recovered_by_itself_may_be_random_but_keeps_its_suspects(self):
        runs = run("4", A), run("3"), run("2", A), run("1")
        self.assertEqual(kind(A, *runs), ("new?", "4", "3"))
        self.assertEqual(kind(A, *runs, same=False), ("new", "4", "3"))

    def test_random_only_on_one_commit(self):
        self.assertEqual(kind(A, run("3", A), run("3"))[0], "random")
        # Random once is no proof that today's failure is.
        self.assertEqual(kind(A, run("3", A), run("2"), run("1", A), run("1")), ("new?", "3", "2"))

    def test_a_run_whose_job_died_proves_nothing(self):
        self.assertEqual(kind(A, run("3", A), run("2", whole=False), run("1")), ("new", "3", "1"))
        self.assertEqual(kind(A, run("3", A), run("2", A, whole=False), run("1")), ("already red", "2", "1"))


class Report(unittest.TestCase):
    def test_one_size_can_be_new_while_another_is_already_red(self):
        small, large = ("e2e/a.spec.ts", "tour 1000x600 › a"), ("e2e/a.spec.ts", "tour 1440x900 › a")
        runs = [{**r, "id": i, "at": "", "conclusion": "failure", "event": "schedule"} for i, r in
                zip((3, 2, 1), (run("3", small, large), run("2", small), run("1")))]
        git = lambda *args, **_: "test('a', () => {});" if args[0] == "show" else ""
        out = io.StringIO()
        with mock.patch.object(why_red, "history", lambda *_: runs), mock.patch.object(why_red, "git", git), \
                mock.patch.object(sys, "argv", ["why_red.py"]), contextlib.redirect_stdout(out):
            why_red.main()
        self.assertIn("[new] e2e/a.spec.ts › tour 1440x900 › a\n", out.getvalue())
        self.assertIn("[already red] e2e/a.spec.ts › tour 1000x600 › a\n", out.getvalue())


class Words(unittest.TestCase):
    SOURCE = """test('first', async () => { await see('Alpine Redoubt card'); });
for (const s of SIZES) test(`second ${s.name}`, async () => { await see(/Press L to open/); });"""

    def test_takes_only_the_named_test(self):
        self.assertIn("Alpine Redoubt", why_red.test_words(self.SOURCE, "tour › first"))
        second = why_red.test_words(self.SOURCE, "tour › second 1000x600")
        self.assertIn("open", " ".join(second))
        self.assertNotIn("Alpine Redoubt", second)

    def test_rank_prefers_rare_words_and_leaves_out_strangers(self):
        merges = {"right": {"Alpine Redoubt", "Choose a"}, "common": {"Choose a"}, "other": {"Open Borders"}}
        self.assertEqual([sha for _, sha in why_red.rank({"Alpine Redoubt", "Choose a"}, merges)], ["right", "common"])


if __name__ == "__main__":
    unittest.main()
