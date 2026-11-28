"""Unit tests for the trusted-base needs-human hygiene workflow (no GitHub writes)."""
import copy
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import needs_human_hygiene as hygiene

REPOSITORY = "samcorcos/legatum"
FORK_REPO = "contributor/legatum"
HEAD = "a" * 40
OTHER_SHA = "b" * 40


def make_pr(
    number=42,
    *,
    state="open",
    draft=False,
    head_sha=HEAD,
    head_repo=REPOSITORY,
    base_ref="master",
    base_repo=REPOSITORY,
    labels=(),
    assignees=(),
    mergeable=None,
    mergeable_state="unknown",
):
    return {
        "number": number,
        "state": state,
        "draft": draft,
        "head": {"sha": head_sha, "repo": {"full_name": head_repo} if head_repo is not None else None},
        "base": {"ref": base_ref, "repo": {"full_name": base_repo}},
        "labels": [{"name": name} for name in labels],
        "assignees": [{"login": login} for login in assignees],
        "mergeable": mergeable,
        "mergeable_state": mergeable_state,
    }


def make_comment(
    body,
    *,
    comment_id=100,
    login="samcorcos",
    author_association="OWNER",
    updated_at="2026-11-28T12:00:00Z",
):
    return {
        "id": comment_id,
        "user": {"login": login},
        "author_association": author_association,
        "updated_at": updated_at,
        "body": body,
    }


def make_check_run(name="ci-ok", *, run_id=10, status="completed", conclusion="success"):
    return {
        "id": run_id,
        "name": name,
        "status": status,
        "conclusion": conclusion,
    }


class FakeAPI:
    repository = REPOSITORY

    def __init__(
        self,
        *,
        pulls=None,
        pull_responses=None,
        comments=None,
        check_runs=None,
    ):
        self._pulls = list(pulls or [])
        self._pull_responses = dict(pull_responses or {})
        self._comments = dict(comments or {})
        self._check_runs = dict(check_runs or {})
        self.calls = []

    def open_pulls(self):
        self.calls.append(("open_pulls",))
        return copy.deepcopy(self._pulls)

    def pull(self, number):
        self.calls.append(("pull", number))
        if number in self._pull_responses:
            resp = self._pull_responses[number]
            if isinstance(resp, list):
                if len(resp) > 1:
                    return copy.deepcopy(resp.pop(0))
                return copy.deepcopy(resp[0])
            return copy.deepcopy(resp)
        for pr in self._pulls:
            if pr["number"] == number:
                return copy.deepcopy(pr)
        raise AssertionError(f"Unknown PR #{number}")

    def comments(self, number):
        self.calls.append(("comments", number))
        return copy.deepcopy(self._comments.get(number, []))

    def check_runs(self, sha, check_name):
        self.calls.append(("check_runs", sha, check_name))
        return copy.deepcopy(self._check_runs.get((sha, check_name), []))

    def remove_label(self, number, label):
        self.calls.append(("remove_label", number, label))

    def add_labels(self, number, labels):
        self.calls.append(("add_labels", number, list(labels)))

    def remove_assignees(self, number, assignees):
        self.calls.append(("remove_assignees", number, list(assignees)))

    def create_comment(self, number, body):
        self.calls.append(("create_comment", number, body))


class MasterPushHygieneTests(unittest.TestCase):
    def test_dirty_pr_with_ci_ok_success_clears_needs_human_and_comments(self):
        listed = make_pr(number=50, labels=("needs-human",), assignees=("samcorcos",))
        live = make_pr(
            number=50,
            labels=("needs-human",),
            assignees=("samcorcos",),
            mergeable=False,
            mergeable_state="dirty",
        )
        api = FakeAPI(
            pulls=[listed],
            pull_responses={50: live},
            check_runs={(HEAD, "ci-ok"): [make_check_run(conclusion="success")]},
        )

        results = hygiene.handle_event(
            api,
            "push",
            {"ref": "refs/heads/master"},
            sleep_fn=lambda _: self.fail("should not sleep when mergeable is known"),
        )

        self.assertEqual(
            results,
            [(50, ["remove:needs-human", "unassign:samcorcos", "add:changes-requested", "comment:conflict-notice"])],
        )
        self.assertIn(("remove_label", 50, "needs-human"), api.calls)
        self.assertIn(("remove_assignees", 50, ["samcorcos"]), api.calls)
        self.assertIn(("add_labels", 50, ["changes-requested"]), api.calls)
        comment_calls = [c for c in api.calls if c[0] == "create_comment"]
        self.assertEqual(len(comment_calls), 1)
        self.assertIn(f"Legatum conflict-notice: {HEAD}", comment_calls[0][2])

    def test_dirty_fork_pr_with_active_ci_approval_marker_clears_needs_human(self):
        listed = make_pr(number=61, head_repo=FORK_REPO, labels=("needs-human",), assignees=("samcorcos",))
        live = make_pr(
            number=61,
            head_repo=FORK_REPO,
            labels=("needs-human",),
            assignees=("samcorcos",),
            mergeable=False,
            mergeable_state="dirty",
        )
        approval = make_comment(f"Legatum ci-approval: {HEAD}\n\nReady for CI approval.")
        api = FakeAPI(
            pulls=[listed],
            pull_responses={61: live},
            comments={61: [approval]},
            check_runs={(HEAD, "ci-ok"): []},
        )

        results = hygiene.handle_event(api, "push", {"ref": "refs/heads/master"}, sleep_fn=lambda _: None)

        self.assertEqual(
            results,
            [(61, ["remove:needs-human", "unassign:samcorcos", "add:changes-requested", "comment:conflict-notice"])],
        )

    def test_dirty_pr_with_ci_ok_failure_preserves_design_hold_needs_human(self):
        # Product/design hold like #318: ci-ok failed and no active ci-approval marker.
        listed = make_pr(number=318, head_repo=FORK_REPO, labels=("needs-human",), assignees=("samcorcos",))
        live = make_pr(
            number=318,
            head_repo=FORK_REPO,
            labels=("needs-human",),
            assignees=("samcorcos",),
            mergeable=False,
            mergeable_state="dirty",
        )
        design_note = make_comment("Holding for maintainer design decision on adding a 12th people.")
        for check_runs in (
            [make_check_run(conclusion="failure")],
            [],
            [make_check_run(run_id=10, conclusion="success"), make_check_run(run_id=11, conclusion="failure")],
        ):
            with self.subTest(check_runs=check_runs):
                api = FakeAPI(
                    pulls=[listed],
                    pull_responses={318: live},
                    comments={318: [design_note]},
                    check_runs={(HEAD, "ci-ok"): check_runs},
                )
                results = hygiene.handle_event(api, "push", {"ref": "refs/heads/master"}, sleep_fn=lambda _: None)
                self.assertEqual(results, [])
                self.assertFalse(
                    any(c[0] in ("remove_label", "remove_assignees", "add_labels", "create_comment") for c in api.calls)
                )

    def test_spoofed_or_superseded_ci_approval_marker_does_not_clear_design_hold(self):
        listed = make_pr(number=318, head_repo=FORK_REPO, labels=("needs-human",))
        live = make_pr(
            number=318,
            head_repo=FORK_REPO,
            labels=("needs-human",),
            mergeable=False,
            mergeable_state="dirty",
        )
        cases = [
            # Untrusted fork author spoofing the marker.
            [
                make_comment(
                    f"Legatum ci-approval: {HEAD}",
                    login="outside-user",
                    author_association="FIRST_TIME_CONTRIBUTOR",
                )
            ],
            # Fenced code example of the marker.
            [make_comment(f"Example:\n```text\nLegatum ci-approval: {HEAD}\n```")],
            # Superseded by a newer trusted comment.
            [
                make_comment(f"Legatum ci-approval: {HEAD}", comment_id=1, updated_at="2026-11-28T10:00:00Z"),
                make_comment("Pausing for design decision.", comment_id=2, updated_at="2026-11-28T11:00:00Z"),
            ],
        ]
        for comments in cases:
            with self.subTest(comments=comments):
                api = FakeAPI(
                    pulls=[listed],
                    pull_responses={318: live},
                    comments={318: comments},
                    check_runs={(HEAD, "ci-ok"): [make_check_run(conclusion="failure")]},
                )
                results = hygiene.handle_event(api, "push", {"ref": "refs/heads/master"}, sleep_fn=lambda _: None)
                self.assertEqual(results, [])
                self.assertFalse(any(c[0] == "remove_label" for c in api.calls))

    def test_mergeable_true_clean_or_blocked_leaves_needs_human_untouched(self):
        for state in ("clean", "blocked", "behind", "unstable"):
            with self.subTest(mergeable_state=state):
                listed = make_pr(number=70, labels=("needs-human",))
                live = make_pr(number=70, labels=("needs-human",), mergeable=True, mergeable_state=state)
                api = FakeAPI(
                    pulls=[listed],
                    pull_responses={70: live},
                    check_runs={(HEAD, "ci-ok"): [make_check_run(conclusion="success")]},
                )
                results = hygiene.handle_event(api, "push", {"ref": "refs/heads/master"}, sleep_fn=lambda _: None)
                self.assertEqual(results, [])
                self.assertFalse(
                    any(c[0] in ("remove_label", "add_labels", "create_comment") for c in api.calls)
                )

    def test_mergeable_unknown_retries_and_handles_resolved_dirty(self):
        listed = make_pr(number=80, labels=("needs-human",))
        unknown = make_pr(number=80, labels=("needs-human",), mergeable=None, mergeable_state="unknown")
        dirty = make_pr(number=80, labels=("needs-human",), mergeable=False, mergeable_state="dirty")
        api = FakeAPI(
            pulls=[listed],
            pull_responses={80: [unknown, unknown, dirty]},
            check_runs={(HEAD, "ci-ok"): [make_check_run(conclusion="success")]},
        )
        sleeps = []

        results = hygiene.handle_event(
            api,
            "push",
            {"ref": "refs/heads/master"},
            max_attempts=4,
            retry_delay_s=5.0,
            sleep_fn=sleeps.append,
        )

        self.assertEqual(sleeps, [5.0, 5.0])
        self.assertEqual(
            results,
            [(80, ["remove:needs-human", "add:changes-requested", "comment:conflict-notice"])],
        )

    def test_mergeable_still_unknown_after_retries_fails_closed(self):
        listed = make_pr(number=81, labels=("needs-human",))
        unknown = make_pr(number=81, labels=("needs-human",), mergeable=None, mergeable_state="unknown")
        api = FakeAPI(
            pulls=[listed],
            pull_responses={81: [unknown, unknown, unknown]},
            check_runs={(HEAD, "ci-ok"): [make_check_run(conclusion="success")]},
        )
        sleeps = []

        results = hygiene.handle_event(
            api,
            "push",
            {"ref": "refs/heads/master"},
            max_attempts=3,
            retry_delay_s=5.0,
            sleep_fn=sleeps.append,
        )

        self.assertEqual(sleeps, [5.0, 5.0])
        self.assertEqual(results, [])
        self.assertFalse(any(c[0] in ("remove_label", "add_labels", "create_comment") for c in api.calls))

    def test_dedupe_marker_prevents_duplicate_conflict_comment(self):
        listed = make_pr(number=90, labels=("needs-human", "changes-requested"))
        live = make_pr(
            number=90,
            labels=("needs-human", "changes-requested"),
            mergeable=False,
            mergeable_state="dirty",
        )
        bot_notice = make_comment(
            hygiene.conflict_notice_body(HEAD),
            login="github-actions[bot]",
            author_association="NONE",
        )
        api = FakeAPI(
            pulls=[listed],
            pull_responses={90: live},
            comments={90: [bot_notice]},
            check_runs={(HEAD, "ci-ok"): [make_check_run(conclusion="success")]},
        )

        results = hygiene.handle_event(api, "push", {"ref": "refs/heads/master"}, sleep_fn=lambda _: None)

        self.assertEqual(results, [(90, ["remove:needs-human"])])
        self.assertFalse(any(c[0] == "create_comment" for c in api.calls))
        self.assertFalse(any(c[0] == "add_labels" for c in api.calls))

    def test_non_master_push_or_draft_or_unlabeled_pr_is_noop(self):
        pr_draft = make_pr(number=91, draft=True, labels=("needs-human",), mergeable=False, mergeable_state="dirty")
        pr_other = make_pr(number=92, labels=("needs-review",), mergeable=False, mergeable_state="dirty")
        api = FakeAPI(pulls=[pr_draft, pr_other])

        self.assertEqual(hygiene.handle_event(api, "push", {"ref": "refs/heads/feature"}), [])
        self.assertEqual(api.calls, [])

        self.assertEqual(hygiene.handle_event(api, "push", {"ref": "refs/heads/master"}), [])
        self.assertEqual(api.calls, [("open_pulls",)])


class PullRequestSynchronizeHygieneTests(unittest.TestCase):
    def test_synchronize_with_needs_human_removes_label_and_unassigns_maintainer(self):
        pr = make_pr(number=101, head_repo=FORK_REPO, labels=("needs-human",), assignees=("samcorcos",))
        api = FakeAPI(pull_responses={101: pr})

        results = hygiene.handle_event(
            api,
            "pull_request_target",
            {"action": "synchronize", "pull_request": pr},
        )

        self.assertEqual(results, [(101, ["remove:needs-human", "unassign:samcorcos"])])
        self.assertIn(("remove_label", 101, "needs-human"), api.calls)
        self.assertIn(("remove_assignees", 101, ["samcorcos"]), api.calls)
        self.assertFalse(any(c[0] in ("add_labels", "create_comment") for c in api.calls))

    def test_synchronize_without_needs_human_is_noop(self):
        pr = make_pr(number=102, labels=("needs-review",))
        api = FakeAPI(pull_responses={102: pr})

        results = hygiene.handle_event(
            api,
            "pull_request_target",
            {"action": "synchronize", "pull_request": pr},
        )

        self.assertEqual(results, [])
        self.assertEqual(api.calls, [])

    def test_synchronize_aborts_if_needs_human_removed_or_pr_closed_on_live_reread(self):
        payload_pr = make_pr(number=103, labels=("needs-human",))
        for live_pr in (
            make_pr(number=103, labels=()),
            make_pr(number=103, state="closed", labels=("needs-human",)),
        ):
            with self.subTest(live_pr=live_pr):
                api = FakeAPI(pull_responses={103: live_pr})
                results = hygiene.handle_event(
                    api,
                    "pull_request_target",
                    {"action": "synchronize", "pull_request": payload_pr},
                )
                self.assertEqual(results, [])
                self.assertFalse(any(c[0] in ("remove_label", "remove_assignees") for c in api.calls))

    def test_unsupported_event_raises(self):
        api = FakeAPI()
        with self.assertRaises(ValueError):
            hygiene.handle_event(api, "issue_comment", {})


if __name__ == "__main__":
    unittest.main()
