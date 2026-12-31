import importlib.util
import pathlib
import unittest
import unittest.mock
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


FAIL = f"Legatum review: chatgpt at {'a' * 40}\npeer: FAIL\n\nA finding."


def pushes(commits, ready=0, comments=()):
    """`commits` are (hour pushed or None, number of parents); `comments` are (hour, body, login)."""
    nodes = [{"commit": {"oid": str(i), "parents": {"totalCount": parents},
                         "checkSuites": {"nodes": [] if hour is None else [{"createdAt": iso(hour)}]}}}
             for i, (hour, parents) in enumerate(commits)]
    return {"headRefOid": str(len(commits) - 1), "history": {"nodes": nodes},
            "timelineItems": {"nodes": [{"createdAt": iso(ready)}] if ready else []},
            "comments": {"nodes": [{"createdAt": iso(h), "body": b, "author": {"login": who}} for h, b, who in comments]}}


class BeforeFinalPush(unittest.TestCase):
    def test_only_the_time_after_a_failed_review_is_charged_to_it(self):
        pr = pushes([(0, 1), (10, 1)], comments=[(9, FAIL, "samcorcos")])
        self.assertEqual(c.before_final_push(at(0), at(10), pr), {"draft": 0, "after_fail": 1, "merge_push": 0, "other_push": 9})

    def test_only_verdicts_the_gate_accepts_count(self):
        for body, who in ((FAIL.replace("peer:", "not-a-role:"), "samcorcos"), (FAIL, "stranger"),
                          ("An example:\npeer: FAIL\n\nText", "samcorcos")):
            pr = pushes([(0, 1), (10, 1)], comments=[(9, body, who)])
            self.assertEqual(c.before_final_push(at(0), at(10), pr)["after_fail"], 0, body)

    def test_a_merge_counts_for_the_push_it_went_out_with(self):
        pr = pushes([(0, 1), (3, 1), (None, 2), (9, 1), (11, 1)], ready=1)
        self.assertEqual(c.before_final_push(at(0), at(11), pr), {"draft": 1, "after_fail": 0, "merge_push": 6, "other_push": 4})


class Rework(unittest.TestCase):
    def test_repeated_reviews_are_counted(self):
        a, b, d = "a" * 40, "b" * 40, "d" * 40
        say = lambda hour, sha, *lines: (hour, f"Legatum review: chatgpt at {sha}\n" + "\n".join(lines) + "\n\nText.", "samcorcos")
        failed_once = pushes([(0, 1)], comments=[say(3, b, "peer: PASS"), say(1, a, "peer: FAIL"), say(2, a, "legatum-docs-reviewer: PASS")])
        approved_twice = pushes([(0, 1)], comments=[say(1, a, "peer: PASS"), say(2, b, "legatum-ui-reviewer: PASS"), say(3, d, "peer: PASS")])
        # A second reviewer's FAIL on the same commit means it was not approved.
        disputed = pushes([(0, 1)], comments=[say(1, a, "peer: PASS"), say(2, a, "legatum-ui-reviewer: FAIL"), say(3, b, "peer: PASS")])
        not_reviewed = pushes([(0, 1)], comments=[(1, "Looks good", "samcorcos")])
        self.assertEqual(c.rework([failed_once, approved_twice, disputed, not_reviewed]),
                         {"reviewed": 3, "first_failed": 2, "commits_reviewed": 7, "passed_then_replaced": 1})

    def test_any_fail_on_a_commit_counts_whatever_came_after(self):
        a, b = "a" * 40, "b" * 40
        say = lambda hour, sha, verdict: (hour, f"Legatum review: chatgpt at {sha}\npeer: {verdict}\n\nText.", "samcorcos")
        for first, second in (("FAIL", "PASS"), ("PASS", "FAIL")):
            pr = pushes([(0, 1)], comments=[say(1, a, first), say(2, a, second), say(3, b, "PASS")])
            got = c.rework([pr])
            self.assertEqual((got["first_failed"], got["passed_then_replaced"]), (1, 0), (first, second))
        pr = pushes([(0, 1)], comments=[say(1, a, "PASS"), say(2, b, "FAIL")])
        self.assertEqual((c.rework([pr])["first_failed"], c.rework([pr])["passed_then_replaced"]), (0, 1))

    def test_reviews_older_than_the_last_100_comments_are_read(self):
        def verdict(sha, v):
            return f"Legatum review: chatgpt at {sha}\npeer: {v}\n\nText."
        bodies = [verdict("a" * 40, "FAIL"), *["Text"] * 99, verdict("b" * 40, "PASS")]
        rest = [{"created_at": iso(i), "body": x, "user": {"login": "samcorcos"}} for i, x in enumerate(bodies)]
        recent = [{"createdAt": r["created_at"], "body": r["body"], "author": r["user"]} for r in rest[-100:]]
        def gh(path, *args):
            if path == "graphql":
                pr = {"number": 7, "comments": {"totalCount": 101, "nodes": recent}}
                return {"data": {"search": {"nodes": [pr], "pageInfo": {"hasNextPage": False, "endCursor": None}}}}
            page = int(path.rsplit("=", 1)[1])
            return rest[100 * (page - 1):100 * page]
        with unittest.mock.patch.object(c, "gh", gh):
            got = c.rework(c.merged_prs(at(0)))
        self.assertEqual((got["first_failed"], got["commits_reviewed"]), (1, 2))


class Stages(unittest.TestCase):
    def test_waiting_on_ci_after_approval(self):
        s = c.stages(at(0), at(1), at(3), at(2), at(4), pushes([(1, 1)]), at(4.5))
        self.assertEqual(s, {"draft": 0, "after_fail": 0, "merge_push": 0, "other_push": 1, "checks_and_review": 1, "ci_only": 1, "review_only": 0, "merge": 1, "deploy": .5})

    def test_waiting_on_review_after_ci(self):
        s = c.stages(at(0), at(1), at(2), at(5), at(5), pushes([(1, 1)]))
        self.assertEqual((s["ci_only"], s["review_only"], s["merge"]), (0, 3, 0))
        self.assertNotIn("deploy", s)

    def test_stages_always_add_up_to_open_time(self):
        # A push before opening, and checks that ended after the merge, must not add or lose time.
        for pushed, ci, review in [(-1, 2, 3), (1, 9, 2), (1, 2, 9), (6, 7, 8), (2, 1, 1)]:
            s = c.stages(at(0), at(pushed), at(ci), at(review), at(5), pushes([(0, 1), (.5, 2), (1, 1)], ready=.2, comments=[(.4, FAIL, "samcorcos")]))
            self.assertAlmostEqual(sum(s.values()), 5)


class Readings(unittest.TestCase):
    def pr(self, nodes):
        return {"mergedAt": iso(9), "mergeCommit": {"oid": "m"}, "commits": {"nodes": [{"commit": {"statusCheckRollup": {"contexts": {"nodes": nodes}}}}]}}

    def check(self, name, conclusion, end, workflow="CI"):
        return {"name": name, "conclusion": conclusion, "completedAt": iso(end),
                "checkSuite": {"createdAt": iso(1), "workflowRun": {"workflow": {"name": workflow}}}}

    def history(self, *states):
        # GitHub lists the newest first.
        return [{"id": i, "context": "peer-review", "state": s, "created_at": iso(t)} for i, (s, t) in enumerate(states)][::-1]

    def test_landing_reads_the_green_check_and_the_approval(self):
        pr = self.pr([self.check("ci-ok", "FAILURE", 2), self.check("ci-ok", "SUCCESS", 3),
                      self.check("evaluate", "SUCCESS", 1, "Peer review"), {}])
        self.assertEqual(c.landing(pr, self.history(("pending", 1), ("success", 4))), (at(1), at(3), at(4)))

    def test_landing_without_an_approval_is_left_out(self):
        self.assertIsNone(c.landing(self.pr([self.check("ci-ok", "SUCCESS", 3)]), self.history(("failure", 2))))

    def test_rechecks_do_not_move_the_approval(self):
        h = self.history(("failure", 1), ("pending", 2), ("success", 2), ("pending", 5), ("success", 5), ("pending", 8))
        self.assertEqual(c.approved(h, at(9)), at(2))

    def test_a_withdrawn_approval_starts_again(self):
        h = self.history(("success", 2), ("pending", 4), ("failure", 4), ("pending", 6), ("success", 6), ("failure", 10))
        self.assertEqual(c.approved(h, at(9)), at(6))

    def test_a_replaced_deploy_goes_live_with_the_next_good_one(self):
        def run(sha, conclusion, start, end):
            return {"head_sha": sha, "published": conclusion == "published", "created_at": iso(start), "updated_at": iso(end)}
        # A success that skipped publishing sits between the replaced deploy and the real one.
        deploys = [run("old", "published", 0, 3), run("m", "cancelled", 1, 2), run("m2", "skipped", 1.5, 1.6), run("next", "published", 2, 5)]
        self.assertEqual(c.go_live(self.pr([]), deploys), at(5))
        self.assertIsNone(c.go_live({"mergeCommit": {"oid": "docs"}}, deploys))
        self.assertEqual(c.go_live(self.pr([]), deploys[:3]), "waiting")

    def test_a_success_that_skipped_the_deploy_did_not_publish(self):
        def jobs(conclusion):
            return lambda path: {"jobs": [{"steps": [{"name": "Deploy to Cloudflare Pages", "conclusion": conclusion}]}]}
        run = {"id": 1, "conclusion": "success", "head_branch": "master"}
        for step, branch, want in [("success", "master", True), ("skipped", "master", False), ("success", "topic", False)]:
            with unittest.mock.patch.object(c, "actions", jobs(step)):
                self.assertEqual(c.published({**run, "head_branch": branch}), want)

    def test_jobs_that_never_ran_do_not_count(self):
        job = {"conclusion": "success", "created_at": iso(0), "started_at": iso(1), "completed_at": iso(3)}
        self.assertEqual(c.job_times([job, {**job, "conclusion": "skipped"}, {**job, "completed_at": None}]), [(60, 120, False)])
        self.assertEqual(c.job_times([{**job, "labels": ["macos-26"]}]), [(60, 120, True)])

    def ci_run(self, number, *conclusions, status="COMPLETED", workflow="CI"):
        """One CI run; `conclusions` are its ci-ok checks, oldest first."""
        return {"status": status, "workflowRun": {"runNumber": number, "workflow": {"name": workflow}},
                "checkRuns": {"nodes": [{"databaseId": i, "conclusion": x} for i, x in enumerate(conclusions)]}}

    def open_pr(self, number, mergeable="MERGEABLE", ci=None, review="SUCCESS", draft=False, ready=None):
        status = review and {"context": {"state": review}}
        return {"number": number, "isDraft": draft, "createdAt": iso(0), "mergeable": mergeable,
                "timelineItems": {"nodes": [{"createdAt": iso(ready)}] if ready else []},
                "commits": {"nodes": [{"commit": {"status": status, "checkSuites": {
                    "nodes": [self.ci_run(1, "SUCCESS")] if ci is None else ci}}}]}}

    def read_open(self, *pages):
        """Run open_prs() against these pages of pull requests."""
        def gh(*args):
            n = next((int(a[6:]) for a in args if a.startswith("after=")), 0)
            return {"data": {"repository": {"pullRequests": {"nodes": pages[n], "pageInfo": {
                "hasNextPage": n + 1 < len(pages), "endCursor": str(n + 1)}}}}}
        with unittest.mock.patch.object(c, "gh", gh), unittest.mock.patch.object(c.time, "sleep") as self.slept:
            return c.open_prs(at(8))

    def test_the_kind_of_job_a_run_waited_for_is_named(self):
        def job(name, start, end, conclusion="success"):
            return {"name": name, "conclusion": conclusion, "created_at": iso(0), "started_at": iso(start), "completed_at": iso(end)}
        mac = [job("ci-ok", 9, 9.5), job("map-3d (1 of 2)", 1, 3), job("map-3d (2 of 2)", 2, 4), job("lint", 0, 1),
               job("art-distinct", 8, 8, "skipped")]  # neither ci-ok, a skipped job nor the other half of map-3d is "the next kind"
        drawing = [job("render-3d (rest)", 0.5, 2), job("lint", 0, 1.5)]
        self.assertEqual(c.finished_last([drawing, mac, mac, [job("lint", 0, 1)], []]),
                         [["map-3d", 2, 6.0, 120, 120], ["render-3d", 1, 0.5, 30, 90]])
        self.assertEqual(c.finished_last([]), [])

    def test_open_pull_requests_are_sorted_by_what_holds_them(self):
        pr = self.open_pr
        no_context = pr(8)
        no_context["commits"]["nodes"][0]["commit"]["status"] = {"context": None}
        got = self.read_open([pr(1), pr(2, "CONFLICTING"), pr(3, ci=[]), pr(4, review="FAILURE"),
                              pr(5, "UNKNOWN", draft=True), pr(6, ready=7), pr(7, review=None), no_context, pr(9, review="PENDING")])
        self.assertEqual(got, {"ready": 8, "conflict": [2], "conflict_unknown": [], "approved_and_green": [1, 6],
                               "age_h_p50": 8, "age_h_p90": 8})
        self.slept.assert_not_called()  # an undecided draft is no reason to ask again

    def test_unknown_conflicts_are_reported_not_called_ready(self):
        got = self.read_open([self.open_pr(1, "UNKNOWN"), self.open_pr(2)])
        self.assertEqual((got["conflict_unknown"], got["approved_and_green"]), ([1], [2]))
        self.slept.assert_called_once()

    def test_every_page_is_read(self):
        self.assertEqual(self.read_open([self.open_pr(1)], [self.open_pr(2)])["approved_and_green"], [1, 2])

    def test_only_the_newest_ci_attempt_counts(self):
        run = self.ci_run
        for name, suites, want in [
                ("failure after success", [run(2, "FAILURE"), run(1, "SUCCESS")], False),
                ("new run not finished", [run(1, "SUCCESS"), run(2, status="QUEUED")], False),
                ("rerun not finished", [run(1, "SUCCESS", status="IN_PROGRESS")], False),
                ("rerun passed", [run(1, "FAILURE", "SUCCESS")], True),
                ("rerun failed", [run(1, "SUCCESS", "FAILURE")], False),
                ("new run passed", [run(2, "SUCCESS"), run(1, "FAILURE")], True),
                ("other workflow", [run(9, "SUCCESS", workflow="Peer review")], False),
                ("no workflow", [{"status": "QUEUED", "workflowRun": None, "checkRuns": {"nodes": []}}], False)]:
            self.assertEqual(c.ci_green({"checkSuites": {"nodes": suites}}), want, name)

    def test_day_old_row_must_be_near_a_day_old(self):
        rows = [{"at": iso(0)}, {"at": iso(20)}]
        self.assertEqual(c.earlier(rows, at(25)), rows[0])
        self.assertIsNone(c.earlier(rows, at(34)))


class OwnMachines(unittest.TestCase):
    CAUSE = {"why": "uses the setting X", "jobs": 2, "offers": 87, "waited_h": 1.5, "ran_h": 3.0, "example": "npx playwright\ntest"}

    def read(self, **run):
        with unittest.mock.patch.object(c.shutil, "which", return_value="legatum-run"), \
                unittest.mock.patch.object(c.subprocess, "run", **run):
            return c.own_machines(24)

    def test_the_reasons_jobs_stayed_are_listed(self):
        body = c.json.dumps({"went": 9, "host_missing": True, "causes": [self.CAUSE]})
        text = "\n".join(c.own_report(self.read(return_value=unittest.mock.Mock(returncode=0, stdout=body))))
        for part in ("9 jobs moved", "did not answer", "1.5 h waiting", "3.0 h running", "kept back 87 times: uses the setting X", "npx playwright test"):
            self.assertIn(part, text)

    def test_a_queue_that_cannot_be_read_is_reported(self):
        good = {"went": 1, "host_missing": False, "causes": [self.CAUSE]}
        bad = [(1, good), (0, None), (0, {"went": 1}), (0, {**good, "host_missing": "false"}), (0, {**good, "went": "1"}),
               (0, {**good, "causes": {}}), (0, {**good, "causes": [{"why": "x"}]})]
        bad += [(0, {**good, "causes": [{**self.CAUSE, k: v}]}) for k, v in
                (("why", None), ("jobs", 1.5), ("offers", True), ("ran_h", None), ("ran_h", "NaN"), ("waited_h", float("nan")))]
        bad = [(code, c.json.dumps(body)) for code, body in bad] + [(0, "usage: ...")]
        runs = [{"return_value": unittest.mock.Mock(returncode=code, stdout=out)} for code, out in bad]
        for run in runs + [{"side_effect": OSError}, {"side_effect": c.subprocess.TimeoutExpired("waits", 45)}]:
            self.assertIn("could not be read", c.own_report(self.read(**run))[1], run)

    def test_most_hours_come_first_then_most_refusals(self):
        causes = [{**self.CAUSE, "why": w, "ran_h": h, "waited_h": 0, "offers": n} for w, h, n in (("few", 0, 1), ("many", 0, 9), ("slow", 5, 0))]
        body = c.json.dumps({"went": 0, "host_missing": False, "causes": causes})
        own = self.read(return_value=unittest.mock.Mock(returncode=0, stdout=body))
        self.assertEqual([x["why"] for x in own["causes"]], ["slow", "many", "few"])

    def test_without_a_queue_nothing_is_said(self):
        with unittest.mock.patch.object(c.shutil, "which", return_value=None):
            self.assertEqual(c.own_report(c.own_machines(24)), [])


if __name__ == "__main__":
    unittest.main()
