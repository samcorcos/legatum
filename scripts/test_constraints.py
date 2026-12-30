import importlib.util
import pathlib
import unittest
from datetime import datetime, timedelta, timezone

PATH = pathlib.Path(__file__).resolve().parents[1] / "tools/ops/constraints.py"
spec = importlib.util.spec_from_file_location("constraints", PATH)
c = importlib.util.module_from_spec(spec)
spec.loader.exec_module(c)

T0 = datetime(2026, 12, 30, tzinfo=timezone.utc)


def at(h):
    return T0 + timedelta(hours=h)


def iso(h):
    return at(h).isoformat().replace("+00:00", "Z")


class Stages(unittest.TestCase):
    def test_waiting_on_ci_after_approval(self):
        s = c.stages(at(0), at(1), at(3), at(2), at(4), at(4.5))
        self.assertEqual(s, {"revising": 1, "checks_and_review": 1, "ci_only": 1, "review_only": 0, "merge": 1, "deploy": .5})

    def test_waiting_on_review_after_ci(self):
        s = c.stages(at(0), at(1), at(2), at(5), at(5))
        self.assertEqual((s["ci_only"], s["review_only"], s["merge"]), (0, 3, 0))
        self.assertNotIn("deploy", s)

    def test_stages_always_add_up_to_open_time(self):
        # A push before opening, and checks that ended after the merge, must not add or lose time.
        for pushed, ci, review in [(-1, 2, 3), (1, 9, 2), (1, 2, 9), (6, 7, 8), (2, 1, 1)]:
            s = c.stages(at(0), at(pushed), at(ci), at(review), at(5))
            self.assertAlmostEqual(sum(s.values()), 5)


class Readings(unittest.TestCase):
    def pr(self, nodes):
        return {"mergeCommit": {"oid": "m"}, "commits": {"nodes": [{"commit": {"statusCheckRollup": {"contexts": {"nodes": nodes}}}}]}}

    def check(self, name, conclusion, end, workflow="CI"):
        return {"__typename": "CheckRun", "name": name, "conclusion": conclusion, "completedAt": iso(end),
                "checkSuite": {"createdAt": iso(1), "workflowRun": {"workflow": {"name": workflow}}}}

    def status(self, state, end):
        return {"__typename": "StatusContext", "context": "peer-review", "state": state, "createdAt": iso(end)}

    def test_landing_reads_the_green_check_and_the_approval(self):
        pr = self.pr([self.check("ci-ok", "FAILURE", 2), self.check("ci-ok", "SUCCESS", 3), self.status("PENDING", 1),
                      self.status("SUCCESS", 4), self.check("evaluate", "SUCCESS", 1, "Peer review")])
        self.assertEqual(c.landing(pr), (at(1), at(3), at(4)))

    def test_landing_without_an_approval_is_left_out(self):
        self.assertIsNone(c.landing(self.pr([self.check("ci-ok", "SUCCESS", 3)])))

    def test_a_replaced_deploy_goes_live_with_the_next_good_one(self):
        def run(sha, conclusion, start, end):
            return {"head_sha": sha, "conclusion": conclusion, "created_at": iso(start), "updated_at": iso(end)}
        deploys = [run("old", "success", 0, 3), run("m", "cancelled", 1, 2), run("next", "success", 2, 5)]
        self.assertEqual(c.go_live(self.pr([]), deploys), at(5))
        self.assertIsNone(c.go_live({"mergeCommit": {"oid": "docs"}}, deploys))

    def test_jobs_that_never_ran_do_not_count(self):
        job = {"conclusion": "success", "created_at": iso(0), "started_at": iso(1), "completed_at": iso(3)}
        self.assertEqual(c.job_times([job, {**job, "conclusion": "skipped"}, {**job, "completed_at": None}]), [(60, 120)])

    def test_day_old_row_must_be_near_a_day_old(self):
        rows = [{"at": iso(0)}, {"at": iso(20)}]
        self.assertEqual(c.earlier(rows, at(25)), rows[0])
        self.assertIsNone(c.earlier(rows, at(34)))


if __name__ == "__main__":
    unittest.main()
