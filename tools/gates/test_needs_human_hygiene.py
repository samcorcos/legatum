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
    updated_at="2026-11-28T12:00:00Z",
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
        "updated_at": updated_at,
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


def make_merge_ready_comment(head_sha=HEAD, *, comment_id=100, updated_at="2026-11-28T12:00:00Z"):
    return make_comment(
        f"Legatum review: claude at {head_sha}\n"
        f"peer: PASS\n"
        f"Legatum handoff: merge-ready at {head_sha}\n\n"
        f"Ready for your independent review and merge decision.",
        comment_id=comment_id,
        updated_at=updated_at,
    )


def make_decision_hold_comment(head_sha=HEAD, *, comment_id=100, updated_at="2026-11-28T12:00:00Z"):
    return make_comment(
        f"Legatum handoff: decision-hold at {head_sha}\n\n"
        f"Holding for maintainer decision before proceeding.",
        comment_id=comment_id,
        updated_at=updated_at,
    )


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
        comment_responses=None,
        check_runs=None,
    ):
        self._pulls = list(pulls or [])
        self._pull_responses = dict(pull_responses or {})
        self._comments = dict(comments or {})
        self._comment_responses = dict(comment_responses or {})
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
        if number in self._comment_responses:
            resp = self._comment_responses[number]
            if len(resp) > 1:
                return copy.deepcopy(resp.pop(0))
            return copy.deepcopy(resp[0])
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
    def test_dirty_pr_with_ci_ok_success_and_merge_ready_handoff_clears_needs_human(self):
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
            comments={50: [make_merge_ready_comment(HEAD)]},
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

    def test_dirty_pr_with_ci_ok_success_and_explicit_decision_hold_preserves_needs_human(self):
        listed = make_pr(number=51, labels=("needs-human",), assignees=("samcorcos",))
        live = make_pr(
            number=51,
            labels=("needs-human",),
            assignees=("samcorcos",),
            mergeable=False,
            mergeable_state="dirty",
        )
        cases = [
            ("explicit-decision-hold", [make_decision_hold_comment(HEAD)], "decision-hold"),
            (
                "merge-ready-superseded-by-decision-hold",
                [
                    make_merge_ready_comment(HEAD, comment_id=10, updated_at="2026-11-28T11:00:00Z"),
                    make_decision_hold_comment(HEAD, comment_id=11, updated_at="2026-11-28T12:00:00Z"),
                ],
                "decision-hold",
            ),
            (
                "conflicting-markers-in-single-comment",
                [
                    make_comment(
                        f"Legatum handoff: merge-ready at {HEAD}\n"
                        f"Legatum handoff: decision-hold at {HEAD}"
                    )
                ],
                "unknown",
            ),
            (
                "conflicting-ci-approval-and-decision-hold-in-single-comment",
                [
                    make_comment(
                        f"Legatum ci-approval: {HEAD}\n"
                        f"Legatum handoff: decision-hold at {HEAD}"
                    )
                ],
                "unknown",
            ),
        ]
        for name, comments, expected_kind in cases:
            with self.subTest(case=name):
                self.assertEqual(
                    hygiene.classify_current_handoff(comments, REPOSITORY, HEAD),
                    expected_kind,
                )
                api = FakeAPI(
                    pulls=[listed],
                    pull_responses={51: live},
                    comments={51: comments},
                    check_runs={(HEAD, "ci-ok"): [make_check_run(conclusion="success")]},
                )
                results = hygiene.handle_event(api, "push", {"ref": "refs/heads/master"}, sleep_fn=lambda _: None)
                self.assertEqual(results, [])
                self.assertFalse(
                    any(c[0] in ("remove_label", "remove_assignees", "add_labels", "create_comment") for c in api.calls)
                )

    def test_dirty_pr_with_ci_ok_success_and_prose_or_invalid_markers_fails_closed(self):
        listed = make_pr(number=52, labels=("needs-human",), assignees=("samcorcos",))
        live = make_pr(
            number=52,
            labels=("needs-human",),
            assignees=("samcorcos",),
            mergeable=False,
            mergeable_state="dirty",
        )
        cases = [
            ("no-comments", []),
            ("generic-prose", [make_comment("Escalating to maintainer for follow-up.")]),
            # Negated prose must classify as unknown and preserve needs-human.
            (
                "negated-prose",
                [
                    make_comment(
                        f"Not ready to merge at {HEAD}. Human approval of the license is needed first."
                    )
                ],
            ),
            # Mixed-recommendation prose must classify as unknown and preserve needs-human.
            (
                "mixed-recommendation-prose",
                [
                    make_comment(
                        f"At {HEAD}, Gemini recommends merge, but ChatGPT recommends waiting for "
                        f"your choice of licensing terms. Your action: choose GPL or MIT."
                    )
                ],
            ),
            # Legacy prose without an explicit machine marker must fail closed.
            (
                "legacy-prose-without-marker",
                [
                    make_comment(
                        f"Legatum review: claude at {HEAD}\npeer: PASS\n\n"
                        f"Ready for your independent review and merge decision."
                    )
                ],
            ),
            # Explicit marker bound to an older/wrong SHA.
            ("wrong-sha-marker", [make_merge_ready_comment(OTHER_SHA)]),
            # Explicit marker inside fenced code block.
            (
                "fenced-marker",
                [make_comment(f"Example:\n```text\nLegatum handoff: merge-ready at {HEAD}\n```")],
            ),
            # Explicit marker inline rather than on its own line.
            (
                "inline-marker",
                [make_comment(f"Note: Legatum handoff: merge-ready at {HEAD}")],
            ),
            # Explicit marker posted by an untrusted user.
            (
                "untrusted-marker",
                [
                    make_comment(
                        f"Legatum handoff: merge-ready at {HEAD}",
                        login="outside-user",
                        author_association="FIRST_TIME_CONTRIBUTOR",
                    )
                ],
            ),
        ]
        for name, comments in cases:
            with self.subTest(case=name):
                self.assertEqual(
                    hygiene.classify_current_handoff(comments, REPOSITORY, HEAD),
                    "unknown",
                )
                api = FakeAPI(
                    pulls=[listed],
                    pull_responses={52: live},
                    comments={52: comments},
                    check_runs={(HEAD, "ci-ok"): [make_check_run(conclusion="success")]},
                )
                results = hygiene.handle_event(api, "push", {"ref": "refs/heads/master"}, sleep_fn=lambda _: None)
                self.assertEqual(results, [])
                self.assertFalse(
                    any(c[0] in ("remove_label", "remove_assignees", "add_labels", "create_comment") for c in api.calls)
                )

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

    def test_dirty_pr_with_ci_ok_failure_preserves_needs_human(self):
        # Even with a merge-ready comment or design note, failing/missing ci-ok does not clear without ci-approval.
        listed = make_pr(number=318, head_repo=FORK_REPO, labels=("needs-human",), assignees=("samcorcos",))
        live = make_pr(
            number=318,
            head_repo=FORK_REPO,
            labels=("needs-human",),
            assignees=("samcorcos",),
            mergeable=False,
            mergeable_state="dirty",
        )
        for comment in (
            make_comment("Holding for maintainer design decision on adding a 12th people."),
            make_merge_ready_comment(HEAD),
        ):
            for check_runs in (
                [make_check_run(conclusion="failure")],
                [],
                [make_check_run(run_id=10, conclusion="success"), make_check_run(run_id=11, conclusion="failure")],
            ):
                with self.subTest(body=comment["body"], check_runs=check_runs):
                    api = FakeAPI(
                        pulls=[listed],
                        pull_responses={318: live},
                        comments={318: [comment]},
                        check_runs={(HEAD, "ci-ok"): check_runs},
                    )
                    results = hygiene.handle_event(api, "push", {"ref": "refs/heads/master"}, sleep_fn=lambda _: None)
                    self.assertEqual(results, [])
                    self.assertFalse(
                        any(
                            c[0] in ("remove_label", "remove_assignees", "add_labels", "create_comment")
                            for c in api.calls
                        )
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

    def test_revalidation_aborts_if_pr_changes_during_comment_or_check_reads(self):
        listed = make_pr(number=65, labels=("needs-human",), assignees=("samcorcos",))
        dirty = make_pr(
            number=65,
            labels=("needs-human",),
            assignees=("samcorcos",),
            mergeable=False,
            mergeable_state="dirty",
        )
        concurrent_states = [
            # Author rebased and pushed a new clean commit during comment/check reads.
            make_pr(
                number=65,
                head_sha=OTHER_SHA,
                labels=("needs-human",),
                assignees=("samcorcos",),
                mergeable=True,
                mergeable_state="clean",
            ),
            # Label was removed concurrently.
            make_pr(
                number=65,
                labels=(),
                mergeable=False,
                mergeable_state="dirty",
            ),
            # Conflict cleared without changing SHA (e.g. master reverted or recalculated clean).
            make_pr(
                number=65,
                labels=("needs-human",),
                mergeable=True,
                mergeable_state="clean",
            ),
            # PR converted to draft or closed concurrently.
            make_pr(
                number=65,
                draft=True,
                labels=("needs-human",),
                mergeable=False,
                mergeable_state="dirty",
            ),
        ]
        for later_pr in concurrent_states:
            with self.subTest(later_pr=later_pr):
                api = FakeAPI(
                    pulls=[listed],
                    pull_responses={65: [dirty, later_pr]},
                    comments={65: [make_merge_ready_comment(HEAD)]},
                    check_runs={(HEAD, "ci-ok"): [make_check_run(conclusion="success")]},
                )
                results = hygiene.handle_event(api, "push", {"ref": "refs/heads/master"}, sleep_fn=lambda _: None)
                self.assertEqual(results, [])
                self.assertEqual([c for c in api.calls if c[0] == "pull"], [("pull", 65), ("pull", 65)])
                self.assertFalse(
                    any(c[0] in ("remove_label", "remove_assignees", "add_labels", "create_comment") for c in api.calls)
                )

    def test_revalidation_aborts_if_design_hold_posted_during_reads(self):
        listed = make_pr(number=66, labels=("needs-human",), assignees=("samcorcos",))
        dirty = make_pr(
            number=66,
            labels=("needs-human",),
            assignees=("samcorcos",),
            mergeable=False,
            mergeable_state="dirty",
        )
        initial_comments = [make_merge_ready_comment(HEAD, comment_id=10, updated_at="2026-11-28T12:00:00Z")]
        updated_comments = initial_comments + [
            make_comment(
                "Pausing for maintainer design decision on scope.",
                comment_id=11,
                updated_at="2026-11-28T12:01:00Z",
            )
        ]
        api = FakeAPI(
            pulls=[listed],
            pull_responses={66: dirty},
            comment_responses={66: [initial_comments, updated_comments]},
            check_runs={(HEAD, "ci-ok"): [make_check_run(conclusion="success")]},
        )

        results = hygiene.handle_event(api, "push", {"ref": "refs/heads/master"}, sleep_fn=lambda _: None)

        self.assertEqual(results, [])
        self.assertFalse(
            any(c[0] in ("remove_label", "remove_assignees", "add_labels", "create_comment") for c in api.calls)
        )

    def test_mergeable_true_clean_or_blocked_leaves_needs_human_untouched(self):
        for state in ("clean", "blocked", "behind", "unstable"):
            with self.subTest(mergeable_state=state):
                listed = make_pr(number=70, labels=("needs-human",))
                live = make_pr(number=70, labels=("needs-human",), mergeable=True, mergeable_state=state)
                api = FakeAPI(
                    pulls=[listed],
                    pull_responses={70: live},
                    comments={70: [make_merge_ready_comment(HEAD)]},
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
            pull_responses={80: [unknown, unknown, dirty, dirty]},
            comments={80: [make_merge_ready_comment(HEAD)]},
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
            comments={81: [make_merge_ready_comment(HEAD)]},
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
        merge_handoff = make_merge_ready_comment(HEAD, comment_id=1, updated_at="2026-11-28T11:00:00Z")
        bot_notice = make_comment(
            hygiene.conflict_notice_body(HEAD),
            comment_id=2,
            login="github-actions[bot]",
            author_association="NONE",
            updated_at="2026-11-28T12:00:00Z",
        )
        api = FakeAPI(
            pulls=[listed],
            pull_responses={90: live},
            comments={90: [merge_handoff, bot_notice]},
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
        pr = make_pr(
            number=101,
            head_sha=HEAD,
            head_repo=FORK_REPO,
            labels=("needs-human",),
            assignees=("samcorcos",),
            updated_at="2026-11-28T12:00:00Z",
        )
        old_handoff = make_merge_ready_comment(OTHER_SHA, comment_id=10, updated_at="2026-11-28T11:00:00Z")
        api = FakeAPI(pull_responses={101: pr}, comments={101: [old_handoff]})

        results = hygiene.handle_event(
            api,
            "pull_request_target",
            {"action": "synchronize", "before": OTHER_SHA, "after": HEAD, "pull_request": pr},
        )

        self.assertEqual(results, [(101, ["remove:needs-human", "unassign:samcorcos"])])
        self.assertIn(("remove_label", 101, "needs-human"), api.calls)
        self.assertIn(("remove_assignees", 101, ["samcorcos"]), api.calls)
        self.assertFalse(any(c[0] in ("add_labels", "create_comment") for c in api.calls))

    def test_delayed_synchronize_preserves_needs_human_when_live_head_advanced(self):
        stale_event_pr = make_pr(
            number=104,
            head_sha=HEAD,
            labels=("needs-human",),
            assignees=("samcorcos",),
            updated_at="2026-11-28T12:00:00Z",
        )
        live_newer_pr = make_pr(
            number=104,
            head_sha=OTHER_SHA,
            labels=("needs-human",),
            assignees=("samcorcos",),
            updated_at="2026-11-28T12:05:00Z",
        )
        api = FakeAPI(pull_responses={104: live_newer_pr})

        results = hygiene.handle_event(
            api,
            "pull_request_target",
            {"action": "synchronize", "before": "c" * 40, "after": HEAD, "pull_request": stale_event_pr},
        )

        self.assertEqual(results, [])
        self.assertFalse(any(c[0] in ("remove_label", "remove_assignees") for c in api.calls))

    def test_delayed_same_head_synchronize_preserves_fresh_trusted_handoff(self):
        pr = make_pr(
            number=105,
            head_sha=HEAD,
            labels=("needs-human",),
            assignees=("samcorcos",),
            updated_at="2026-11-28T12:00:00Z",
        )
        fresh_cases = [
            # Fresh CI-approval marker for the synchronized head.
            make_comment(f"Legatum ci-approval: {HEAD}", comment_id=20, updated_at="2026-11-28T12:00:00Z"),
            # Fresh trusted review/merge handoff referencing the synchronized head.
            make_merge_ready_comment(HEAD, comment_id=21, updated_at="2026-11-28T12:00:00Z"),
            # Fresh trusted decision comment posted after synchronize without repeating the SHA.
            make_comment(
                "Holding for maintainer design decision.",
                comment_id=22,
                updated_at="2026-11-28T12:01:00Z",
            ),
        ]
        for comment in fresh_cases:
            with self.subTest(body=comment["body"]):
                api = FakeAPI(pull_responses={105: pr}, comments={105: [comment]})
                results = hygiene.handle_event(
                    api,
                    "pull_request_target",
                    {"action": "synchronize", "before": OTHER_SHA, "after": HEAD, "pull_request": pr},
                )
                self.assertEqual(results, [])
                self.assertFalse(any(c[0] in ("remove_label", "remove_assignees") for c in api.calls))

    def test_synchronize_aborts_if_live_head_or_handoff_changes_before_mutation(self):
        pr = make_pr(
            number=106,
            head_sha=HEAD,
            labels=("needs-human",),
            assignees=("samcorcos",),
            updated_at="2026-11-28T12:00:00Z",
        )
        newer_pr = make_pr(
            number=106,
            head_sha=OTHER_SHA,
            labels=("needs-human",),
            assignees=("samcorcos",),
            updated_at="2026-11-28T12:02:00Z",
        )
        api = FakeAPI(pull_responses={106: [pr, newer_pr]}, comments={106: []})

        results = hygiene.handle_event(
            api,
            "pull_request_target",
            {"action": "synchronize", "before": "c" * 40, "after": HEAD, "pull_request": pr},
        )

        self.assertEqual(results, [])
        self.assertEqual([c for c in api.calls if c[0] == "pull"], [("pull", 106), ("pull", 106)])
        self.assertFalse(any(c[0] in ("remove_label", "remove_assignees") for c in api.calls))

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
