"""Security boundaries for the trusted-base peer review gate (no GitHub writes)."""
import copy
import os
import json
import sys
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import peer_review as gate

HEAD = "a" * 40
BASE = "b" * 40
REPOSITORY = "samcorcos/legatum"
DOCS = "legatum-docs-reviewer"


def pr():
    return {"state": "open", "draft": False, "user": {"login": "samcorcos"},
            "labels": [{"name": "author:chatgpt"}],
            "head": {"sha": HEAD, "ref": "chatgpt/task", "repo": {"full_name": REPOSITORY}},
            "base": {"sha": BASE, "ref": "master", "repo": {"full_name": REPOSITORY}}}


def comment(family="gemini", verdict="peer: PASS", number=1, sha=HEAD, day=1):
    return {"id": number, "user": {"login": "samcorcos"},
            "updated_at": f"2026-11-{day:02d}T12:00:00Z",
            "body": f"Legatum review: {family} at {sha}\n{verdict}\n\nChecked the changed paths and required behavior."}


class FakeAPI:
    repository = REPOSITORY
    comments = gate.GitHub.comments

    def __init__(self, comments=None, refreshed_pr=None, refreshed_comments=None):
        self.initial = pr()
        self.refreshed_pr = refreshed_pr
        self.initial_comments = comments if comments is not None else [comment()]
        self.refreshed_comments = refreshed_comments
        self.calls = []
        self.pr_reads = 0

    def request(self, method, path, data=None):
        self.calls.append((method, path, copy.deepcopy(data)))
        if path.startswith("/pulls/"):
            self.pr_reads += 1
            return copy.deepcopy(self.refreshed_pr if self.pr_reads > 1 and self.refreshed_pr is not None else self.initial)
        if method == "POST" and path.startswith("/statuses/"):
            return {}
        if path.startswith("/issues/"):
            page = int(path.rsplit("=", 1)[1])
            rows = self.refreshed_comments if self.pr_reads > 1 and self.refreshed_comments is not None else self.initial_comments
            return copy.deepcopy(rows[(page - 1) * 100:page * 100])
        raise AssertionError((method, path))


class ParsingTests(unittest.TestCase):
    def test_canonical_and_crlf(self):
        row = comment(verdict=f"peer: PASS\n{DOCS}: PASS")
        self.assertEqual(gate.parse_comment(row), ("gemini", HEAD, {"peer": "PASS", DOCS: "PASS"}))
        row["body"] = row["body"].replace("\n", "\r\n")
        self.assertIsNotNone(gate.parse_comment(row))

    def test_rejects_noncanonical_comments(self):
        original = comment()["body"]
        bodies = ["Example:\n" + original, "```\n" + original + "\n```", "> " + original,
                  original.replace(HEAD, HEAD[:7]), original.replace(HEAD, HEAD.upper()),
                  original.replace("gemini", "unknown"), original.replace("PASS", "pass"),
                  original.replace("peer: PASS", "unknown: PASS"),
                  original.replace("peer: PASS", "peer: PASS\npeer: FAIL"),
                  original.split("\n\n")[0] + "\n\n", None]
        for body in bodies:
            with self.subTest(body=body):
                row = comment()
                row["body"] = body
                self.assertIsNone(gate.parse_comment(row))
        row = comment()
        row["user"]["login"] = "outside-user"
        self.assertIsNone(gate.parse_comment(row))

    def test_event_numbers_and_issue_skip(self):
        self.assertIsNone(gate.pr_number("issue_comment", {"issue": {"number": 4}}))
        self.assertEqual(gate.pr_number("issue_comment", {"issue": {"number": 4, "pull_request": {}}}), 4)
        self.assertEqual(gate.pr_number("pull_request_target", {"pull_request": {"number": 5}}), 5)
        self.assertEqual(gate.pr_number("workflow_dispatch", {}, "6"), 6)
        for value in [True, 0, -1, "1/../../", "1\n", "01"]:
            with self.assertRaises(ValueError):
                gate.pr_number("workflow_dispatch", {}, value)


class VerdictTests(unittest.TestCase):
    def test_independent_peer_and_author_specialist(self):
        rows = [comment("chatgpt", f"{DOCS}: PASS"), comment(number=2)]
        self.assertEqual(gate.evaluate(rows, HEAD, {"chatgpt"}, {DOCS}), [])
        self.assertTrue(gate.evaluate(rows, HEAD, {"chatgpt", "gemini"}, {DOCS}))
        self.assertTrue(gate.evaluate([comment("chatgpt")], HEAD, {"chatgpt"}, set()))
        self.assertTrue(gate.evaluate([comment(sha=BASE)], HEAD, {"chatgpt"}, set()))

    def test_latest_per_family_role_and_outstanding_failures(self):
        rows = [comment(), comment(verdict="peer: FAIL", number=2, day=2), comment("claude", number=3, day=3)]
        self.assertIn("Outstanding failures", gate.evaluate(rows, HEAD, {"chatgpt"}, set())[0])
        rows.append(comment(number=4, day=4))
        self.assertEqual(gate.evaluate(rows, HEAD, {"chatgpt"}, set()), [])
        # Editing an older failure later revokes its family's newer PASS.
        rows[1]["updated_at"] = "2026-11-05T12:00:00Z"
        self.assertTrue(gate.evaluate(rows, HEAD, {"chatgpt"}, set()))

    def test_deletion_and_edit_revoke_approval(self):
        self.assertTrue(gate.evaluate([], HEAD, {"chatgpt"}, set()))
        row = comment()
        row["body"] = "Approval withdrawn"
        self.assertTrue(gate.evaluate([row], HEAD, {"chatgpt"}, set()))

    def test_identity_and_human_required_provenance(self):
        self.assertEqual(gate.identity(pr(), REPOSITORY), {"chatgpt"})
        rows = []
        for branch in ["chatgpt", "chatgpt/", "claude/task", "fix/task"]:
            row = pr()
            row["head"]["ref"] = branch
            rows.append(row)
        for labels in [[], [{"name": "author:unknown"}]]:
            row = pr()
            row["labels"] = labels
            rows.append(row)
        outside = []
        for repo in [{"full_name": "outsider/fork"}, None]:
            row = pr()
            row["head"]["repo"] = repo
            outside.append(row)
        row = pr()
        row["user"]["login"] = "outside-user"
        outside.append(row)
        for row in rows:
            with self.subTest(row=row):
                self.assertIsNone(gate.identity(row, REPOSITORY))
        for row in outside:
            with self.subTest(row=row):
                self.assertIs(gate.identity(row, REPOSITORY), gate.OUTSIDE)
        for field, value in [("ref", "other"), ("repo", {"full_name": "outsider/repo"}), ("sha", "bad")]:
            row = pr()
            row["base"][field] = value
            with self.assertRaises(ValueError):
                gate.identity(row, REPOSITORY)
        row = pr()
        row["labels"].append({"name": "author:claude"})
        self.assertEqual(gate.identity(row, REPOSITORY), {"chatgpt", "claude"})

    def test_human_approval_never_replaces_an_independent_family(self):
        human = comment("human")
        self.assertEqual(gate.parse_comment(human), ("human", HEAD, {"peer": "PASS"}))
        for authors in [{"chatgpt"}, {"chatgpt", "claude"}, gate.OUTSIDE]:
            self.assertIn("Missing peer PASS", gate.evaluate([human], HEAD, authors, set())[0])
            for needs_human in [False, True]:
                self.assertEqual(gate.evaluate([human, comment(number=2)], HEAD, authors, set(), needs_human), [])
        # A contributing family or a stale verdict leaves it blocked.
        for family, sha in [("chatgpt", HEAD), ("claude", HEAD), ("gemini", BASE)]:
            rows = [human, comment(family, number=2, sha=sha)]
            self.assertIn("(gemini)", gate.evaluate(rows, HEAD, {"chatgpt", "claude"}, set())[0])

    def test_all_three_families_need_two_distinct_agent_peers_on_head(self):
        all_authors = set(gate.FAMILIES)
        human = comment("human")
        claude = comment("claude", number=2)
        gemini = comment("gemini", number=3)
        stale_gemini = comment("gemini", number=4, sha=BASE)
        # Human alone, one family alone, or one family plus a stale second family stays blocked.
        for rows in [[human], [claude], [human, claude], [claude, stale_gemini]]:
            self.assertIn("at least two different families", gate.evaluate(rows, HEAD, all_authors, set())[0])
        # Two distinct families on the current head pass (and still require human when needs_human=True).
        self.assertEqual(gate.evaluate([claude, gemini], HEAD, all_authors, set()), [])
        self.assertIn("Missing human peer PASS", gate.evaluate([claude, gemini], HEAD, all_authors, set(), True)[0])
        self.assertEqual(gate.evaluate([claude, gemini, human], HEAD, all_authors, set(), True), [])
        # An outstanding FAIL from the third family still blocks.
        rows = [claude, gemini, comment("chatgpt", "peer: FAIL", number=5)]
        self.assertIn("Outstanding failures", gate.evaluate(rows, HEAD, all_authors, set())[0])

    def test_needed_human_approval_adds_to_peer_and_specialists(self):
        human, peer = comment("human"), comment(number=2)
        self.assertIn("Missing human peer PASS", gate.evaluate([peer], HEAD, set(), set(), True)[0])
        stale = comment("human", sha=BASE)
        self.assertIn("Missing human peer PASS", gate.evaluate([stale, peer], HEAD, set(), set(), True)[0])
        self.assertIn("Missing specialist", gate.evaluate([human, peer], HEAD, set(), {DOCS}, True)[0])
        rows = [human, peer, comment("chatgpt", f"{DOCS}: PASS", number=3)]
        self.assertEqual(gate.evaluate(rows, HEAD, set(), {DOCS}, True), [])
        rows.append(comment("claude", "peer: FAIL", number=4))
        self.assertIn("Outstanding failures", gate.evaluate(rows, HEAD, set(), {DOCS}, True)[0])
        human["user"]["login"] = "outside-user"
        self.assertIsNone(gate.parse_comment(human))
        self.assertTrue(gate.evaluate([human, peer], HEAD, set(), set(), True))


class EvaluationTests(unittest.TestCase):
    def run_gate(self, api, classifier=None):
        result = gate.run(api, 381, classifier or (lambda *_: set()))
        self.assertEqual(api.calls[1][2]["state"], "pending")
        self.assertEqual(api.calls[1][:2], ("POST", f"/statuses/{HEAD}"))
        self.assertEqual(api.calls[-1][:2], api.calls[1][:2])
        self.assertEqual(api.calls[-1][2]["state"], "success" if result else "failure")
        return result

    def test_status_payload_and_full_run_log(self):
        api = FakeAPI()
        with patch.dict(os.environ, GITHUB_RUN_ID="1234"), patch("builtins.print") as log:
            self.assertFalse(self.run_gate(api, lambda *_: {"a" * 200}))
        for _, _, data in (api.calls[1], api.calls[-1]):
            self.assertEqual(data["context"], "peer-review")
            self.assertEqual(data["target_url"], f"https://github.com/{REPOSITORY}/actions/runs/1234")
            self.assertLessEqual(len(data["description"]), 140)
            self.assertNotIn("\n", data["description"])
        self.assertIn("a" * 200, log.call_args.args[0])

    def test_interruption_leaves_only_pending(self):
        api = FakeAPI()
        with patch.object(api, "comments", side_effect=KeyboardInterrupt), self.assertRaises(KeyboardInterrupt):
            gate.run(api, 381, lambda *_: set())
        self.assertEqual([data["state"] for method, _, data in api.calls if method == "POST"], ["pending"])

    def test_paginated_success(self):
        rows = [{**comment(number=i), "body": "Ordinary discussion"} for i in range(1, 101)] + [comment(number=101)]
        api = FakeAPI(rows)
        self.assertTrue(self.run_gate(api))
        self.assertEqual(sum("page=2" in call[1] for call in api.calls), 2)

    def test_changed_head_labels_and_revoked_comments_fail_closed(self):
        for change in ["head", "labels", "delete", "edit"]:
            api = FakeAPI()
            if change in {"head", "labels"}:
                api.refreshed_pr = pr()
                if change == "head":
                    api.refreshed_pr["head"]["sha"] = "c" * 40
                else:
                    api.refreshed_pr["labels"].append({"name": "changes-requested"})
            else:
                api.refreshed_comments = [] if change == "delete" else [comment(verdict="peer: FAIL")]
            with self.subTest(change=change):
                self.assertFalse(self.run_gate(api))

    def test_irrelevant_repository_metadata_does_not_invalidate(self):
        refreshed = pr()
        refreshed["head"]["repo"]["stargazers_count"] = 12
        self.assertTrue(self.run_gate(FakeAPI(refreshed_pr=refreshed)))

    def test_classifier_failure_and_missing_specialists_fail_closed(self):
        def broken(*_):
            raise RuntimeError("git diff failed")
        api = FakeAPI()
        with self.assertRaisesRegex(RuntimeError, "git diff failed"):
            gate.run(api, 381, broken)
        self.assertEqual(api.calls[-1][2]["state"], "error")
        self.assertFalse(self.run_gate(FakeAPI(), lambda *_: {DOCS}))

    def test_comments_read_failure_reports_error(self):
        api = FakeAPI()
        with patch.object(api, "comments", side_effect=RuntimeError("GitHub unavailable")):
            with self.assertRaisesRegex(RuntimeError, "GitHub unavailable"):
                gate.run(api, 381, lambda *_: set())
        self.assertEqual(api.calls[-1][2]["state"], "error")

    def test_closed_pr_skips_post_and_concurrent_closure_blocks(self):
        api = FakeAPI()
        api.initial["state"] = "closed"
        self.assertIsNone(gate.run(api, 381))
        self.assertEqual(len(api.calls), 1)
        for rows in [[], [comment()]]:
            closed = pr()
            closed["state"] = "closed"
            api = FakeAPI(rows, refreshed_pr=closed)
            self.assertFalse(gate.run(api, 381, lambda *_: set()))
            self.assertEqual(api.calls[-1][2]["state"], "error")

    def test_main_waiting_is_success_but_operational_failure_raises(self):
        with tempfile.TemporaryDirectory() as directory:
            event = Path(directory) / "event.json"
            event.write_text(json.dumps({"inputs": {"pr": "381"}}))
            env = {"GITHUB_EVENT_PATH": str(event), "GITHUB_EVENT_NAME": "workflow_dispatch",
                   "GITHUB_REPOSITORY": REPOSITORY, "GITHUB_TOKEN": "test"}
            api = FakeAPI()
            api.initial["draft"] = True
            with patch.dict(os.environ, env), patch.object(gate, "GitHub", return_value=api):
                self.assertEqual(gate.main(), 0)
            self.assertEqual(api.calls[-1][2]["state"], "failure")
            api = FakeAPI()
            run = gate.run
            with patch.dict(os.environ, env), patch.object(gate, "GitHub", return_value=api), \
                    patch.object(api, "comments", side_effect=RuntimeError("API unavailable")), \
                    patch.object(gate, "run", side_effect=lambda api, number: run(api, number, lambda *_: set())):
                with self.assertRaisesRegex(RuntimeError, "API unavailable"):
                    gate.main()
            self.assertEqual(api.calls[-1][2]["state"], "error")

    def test_human_only_route_and_noncanonical_approval(self):
        fenced = lambda *_: ["app/package.json"]
        for body in [comment()["body"], "Example:\n" + comment("human")["body"], comment("human", sha=BASE)["body"]]:
            api = FakeAPI([{**comment(), "body": body}])
            api.initial["head"]["repo"]["full_name"] = "outside/fork"
            with patch("builtins.print") as log:
                self.assertFalse(gate.run(api, 381, lambda *_: set(), fenced))
            self.assertIn("maintainer-only paths: app/package.json", log.call_args.args[0])
        human = comment("human", f"peer: PASS\n{DOCS}: PASS\n{gate.DESIGN}: PASS")
        for rows, passes in [([human], False), ([human, comment(number=2)], True)]:
            api = FakeAPI(rows)
            api.initial["head"]["repo"]["full_name"] = "outside/fork"
            self.assertEqual(gate.run(api, 381, lambda *_: {DOCS}, fenced), passes)

    def test_unclear_authorship_stays_blocked_until_it_is_declared(self):
        everyone = [comment(f, number=n) for n, f in enumerate(sorted(gate.FAMILIES) + ["human"], 1)]
        for branch, labels in [("fix/task", []), ("fix/task", ["author:gemini"]), ("gemini/task", []),
                               ("gemini/task", ["author:claude"]), ("gemini/task", ["author:unknown"])]:
            with self.subTest(branch=branch, labels=labels), patch("builtins.print") as log:
                self.assertFalse(self.run_labelled(everyone, branch, labels))
                self.assertIn("Unclear authorship", log.call_args.args[0])

    def test_declared_human_work_needs_the_maintainer_and_an_uninvolved_family(self):
        human = comment("human", number=2)
        for branch, labels, reviewer, passes in [
            ("fix/task", ["author:human"], "gemini", True),
            ("fix/task", ["author:human", "author:gemini"], "claude", True),
            ("fix/task", ["author:human", "author:gemini"], "gemini", False),
            ("gemini/task", ["author:human"], "gemini", False),
        ]:
            with self.subTest(branch=branch, labels=labels, reviewer=reviewer):
                self.assertFalse(self.run_labelled([human], branch, labels))
                self.assertFalse(self.run_labelled([comment(reviewer)], branch, labels))
                self.assertEqual(self.run_labelled([comment(reviewer), human], branch, labels), passes)
        # The label asks for the maintainer on a fork too, whatever paths it touches.
        design = comment("claude", f"peer: PASS\n{gate.DESIGN}: PASS")
        for rows, passes in [([design], False), ([design, human], True)]:
            self.assertEqual(self.run_labelled(rows, "task", ["author:human"], "outside/fork"), passes)
        # Human + all three agent families needs two distinct agent peers plus human.
        all_labels = ["author:human"] + [f"author:{f}" for f in sorted(gate.FAMILIES)]
        self.assertFalse(self.run_labelled([comment("claude"), human], "fix/task", all_labels))
        self.assertFalse(self.run_labelled([comment("claude"), comment("gemini", number=3)], "fix/task", all_labels))
        self.assertTrue(self.run_labelled([comment("claude"), comment("gemini", number=3), human],
                                          "fix/task", all_labels))

    def test_outside_pr_excludes_every_declared_contributor(self):
        approvals = f"peer: PASS\n{gate.DESIGN}: PASS"
        human = comment("human", number=2)
        all_labels = [f"author:{f}" for f in sorted(gate.FAMILIES)]
        for fenced in [[], ["app/package.json"]]:
            for labels, reviewer, passes in [
                (["author:chatgpt"], "chatgpt", False),
                (["author:chatgpt"], "claude", True),
                (all_labels, "claude", False),
            ]:
                with self.subTest(fenced=fenced, labels=labels, reviewer=reviewer):
                    rows = [comment(reviewer, approvals), human]
                    self.assertEqual(self.run_labelled(rows, "task", labels, "outside/fork", fenced), passes)
            # When all three families contributed to a fork, two distinct families pass (plus human if fenced).
            two_peers = [comment("claude", approvals), comment("gemini", number=3)]
            self.assertEqual(self.run_labelled(two_peers, "task", all_labels, "outside/fork", fenced), not fenced)
            self.assertTrue(self.run_labelled(two_peers + [human], "task", all_labels, "outside/fork", fenced))

    def run_labelled(self, rows, branch, labels, repo=REPOSITORY, fenced=()):
        api = FakeAPI(rows)
        api.initial["head"].update(ref=branch, repo={"full_name": repo})
        api.initial["labels"] = [{"name": name} for name in labels]
        return gate.run(api, 381, lambda *_: set(), lambda *_: list(fenced))

    def test_outside_pr_outside_fence_takes_any_family_peer(self):
        both = f"peer: PASS\n{DOCS}: PASS\n{gate.DESIGN}: PASS"
        api = FakeAPI([comment("claude", f"peer: PASS\n{DOCS}: PASS")])
        api.initial["head"]["repo"]["full_name"] = "outside/fork"
        self.assertFalse(gate.run(api, 381, lambda *_: {DOCS}, lambda *_: []))
        self.assertIn(gate.DESIGN, api.calls[-1][2]["description"])
        for family in ["claude", "chatgpt", "gemini", "human"]:
            api = FakeAPI([comment(family, both)])
            api.initial["head"].update(ref="patch-1", repo={"full_name": "outside/fork"})
            api.initial["user"]["login"] = "outside-user"
            api.initial["labels"] = []
            self.assertEqual(gate.run(api, 381, lambda *_: {DOCS}, lambda *_: []), family != "human")
        api = FakeAPI([comment("claude")])
        api.initial["head"]["repo"]["full_name"] = "outside/fork"
        self.assertFalse(gate.run(api, 381, lambda *_: {DOCS}, lambda *_: []))
        # A malformed agent PR still needs a human, and the fence is only consulted for outside PRs.
        api = FakeAPI([comment("gemini")])
        api.initial["labels"] = []
        self.assertFalse(gate.run(api, 381, lambda *_: set(), lambda *_: self.fail("fence called")))

    def test_outside_fence_paths(self):
        for path in [".github/workflows/ci.yml", ".github/dependabot.yml", ".claude/hooks/x.sh", "tools/gates/check.py",
                     "tools/ci/local-ci.sh", "infra/relay/src/index.ts", "scripts/build-web.sh", "docs/ops/multi-agent.md",
                     "docs/design/principles-of-victory.md", "app/hosted/_headers", "app/src/net/tunnel.ts", "app/src/platform/gameUpload.ts",
                     "app/src/relaySocket.ts", "app/src/frameTelemetry.ts", "SECURITY.md", "CLAUDE.md", "AGENTS.md",
                     "GEMINI.md", ".gitattributes", "rust-toolchain.toml", "Cargo.lock", "crates/ai/Cargo.toml",
                     "app/package.json", "app/package-lock.json", "crates/wasm/build.rs", "app/vite.config.ts",
                     "tools/art/x.sh", "tools/sim/run.py", "tools/games/analyse_games.py"]:
            with self.subTest(path=path):
                self.assertTrue(gate.OUTSIDE_FENCE.search(path))
        for path in ["README.md", "crates/core/src/rules/combat.rs", "app/src/ui/Advisor.tsx", "docs/learnings.md",
                     "app/src/map/render.ts", "CONTRIBUTING.md"]:
            with self.subTest(path=path):
                self.assertFalse(gate.OUTSIDE_FENCE.search(path))

    def test_strict_git_errors_do_not_become_empty_diffs(self):
        with patch.object(gate.subprocess, "run") as process:
            process.return_value.returncode = 1
            with self.assertRaises(RuntimeError):
                gate.strict_git(".", "diff", BASE, HEAD)
            args = process.call_args.args[0]
            self.assertIn("--no-textconv", args)
            self.assertIn("--no-ext-diff", args)

    def test_invalid_utf8_in_git_metadata_still_fails(self):
        with patch.object(gate.subprocess, "run") as process:
            process.return_value.returncode = 0
            process.return_value.stdout = b"bad\x86"
            for args in [("diff", "--name-only", "-z", BASE, HEAD), ("rev-parse", "HEAD")]:
                with self.subTest(args=args), self.assertRaises(UnicodeDecodeError):
                    gate.strict_git(".", *args)

    def test_real_git_classifies_data_without_executing_pr_code(self):
        with tempfile.TemporaryDirectory() as directory:
            source = Path(directory) / "source"
            checkout = Path(directory) / "checkout"
            def git(where, *args):
                return subprocess.check_output(["git", "-C", str(where), *args], stderr=subprocess.DEVNULL, text=True).strip()
            source.mkdir()
            git(source, "init", "-b", "master")
            git(source, "config", "user.name", "Test")
            git(source, "config", "user.email", "test@example.com")
            (source / "README.md").write_text("Base\n")
            git(source, "add", ".")
            git(source, "commit", "-m", "Base")
            base = git(source, "rev-parse", "HEAD")
            git(source, "checkout", "-b", "chatgpt/test")
            (source / "app/src").mkdir(parents=True)
            (source / "app/src/example.ts").write_text('const message = "Automate your city to improve its economy";\n')
            (source / "tools/gates").mkdir(parents=True)
            (source / "tools/gates/check.py").write_text('raise RuntimeError("PR code must never execute")\n')
            git(source, "add", ".")
            git(source, "commit", "-m", "Untrusted proposed changes")
            head = git(source, "rev-parse", "HEAD")
            git(source, "update-ref", "refs/pull/381/head", head)
            git(source, "checkout", "master")
            (source / "README.md").write_text("Trusted master advanced\n")
            git(source, "add", ".")
            git(source, "commit", "-m", "Advance trusted master")
            trusted = git(source, "rev-parse", "HEAD")
            self.assertNotEqual(trusted, base)
            subprocess.check_call(["git", "clone", "--quiet", "--branch", "master", str(source), str(checkout)])
            row = pr()
            row["base"]["sha"], row["head"]["sha"] = base, head
            row["head"]["repo"]["full_name"] = "outside/fork"
            self.assertIs(gate.identity(row, REPOSITORY), gate.OUTSIDE)
            roles = gate.required_roles(row, 381, str(checkout))
            self.assertEqual(gate.outside_fence(row, 381, str(checkout)), ["tools/gates/check.py"])
            self.assertIn(DOCS, roles)
            self.assertIn("legatum-plain-language-reviewer", roles)
            self.assertEqual(git(checkout, "rev-parse", "HEAD"), trusted)
            self.assertFalse((checkout / "tools/gates/check.py").exists())

            # Git includes raw bytes without a NUL in the patch alongside the player text.
            git(source, "checkout", "chatgpt/test")
            (source / "cliff.u8").write_bytes(b"\x86\xff\n")
            git(source, "add", "cliff.u8")
            git(source, "commit", "-m", "Add raw height data")
            row["head"]["sha"] = git(source, "rev-parse", "HEAD")
            git(source, "update-ref", "refs/pull/381/head", row["head"]["sha"])
            self.assertEqual(gate.required_roles(row, 381, str(checkout)), roles)

    def test_classifier_uses_strict_git_and_restores_helper(self):
        original = gate.common.git
        outputs = [BASE, "", HEAD, BASE, "docs/example.md\0"]
        def classify(*_):
            self.assertIs(gate.common.git, strict)
            raise RuntimeError("diff failed")
        with patch.object(gate, "strict_git", side_effect=outputs) as strict, patch.object(gate.check, "classify", side_effect=classify):
            with self.assertRaises(RuntimeError):
                gate.required_roles(pr(), 381)
        self.assertIs(gate.common.git, original)


class MultiPRFakeAPI:
    repository = REPOSITORY
    comments = gate.GitHub.comments

    def __init__(self, prs, comments_by_pr, commit_pulls=None):
        self.prs = prs
        self.comments_by_pr = comments_by_pr
        self.commit_pulls = commit_pulls or {}
        self.calls = []

    def request(self, method, path, data=None):
        self.calls.append((method, path, copy.deepcopy(data)))
        if path.startswith("/pulls/"):
            number = int(path.split("/")[2])
            return copy.deepcopy(self.prs[number])
        if method == "POST" and path.startswith("/statuses/"):
            return {}
        if path.startswith("/issues/"):
            number = int(path.split("/")[2])
            page = int(path.rsplit("=", 1)[1])
            rows = self.comments_by_pr.get(number, [])
            return copy.deepcopy(rows[(page - 1) * 100:page * 100])
        if path.startswith("/commits/") and "/pulls" in path:
            sha = path.split("/")[2]
            return copy.deepcopy(self.commit_pulls.get(sha, []))
        raise AssertionError((method, path))


class MergeGroupTests(unittest.TestCase):
    MG_HEAD = "d" * 40
    PR1_HEAD = "1" * 40
    PR2_HEAD = "2" * 40

    def make_pr(self, number, sha, author="chatgpt", **overrides):
        row = pr()
        row["number"] = number
        row["head"]["sha"] = sha
        row["head"]["ref"] = f"{author}/task-{number}"
        row["labels"] = [{"name": f"author:{author}"}]
        row.update(overrides)
        return row

    def make_mg(self, head_sha=None, base_sha=BASE, head_ref=None):
        return {
            "head_sha": head_sha or self.MG_HEAD,
            "base_sha": base_sha,
            "base_ref": "refs/heads/master",
            "head_ref": head_ref or f"refs/heads/gh-readonly-queue/master/pr-412-{BASE[:7]}",
        }

    def test_single_and_multi_pr_merge_group_success(self):
        prs = {
            411: self.make_pr(411, self.PR1_HEAD, author="claude"),
            412: self.make_pr(412, self.PR2_HEAD, author="gemini"),
        }
        comments = {
            411: [comment("claude", f"{DOCS}: PASS", number=1, sha=self.PR1_HEAD),
                  comment("gemini", "peer: PASS", number=2, sha=self.PR1_HEAD)],
            412: [comment("gemini", f"{DOCS}: PASS", number=3, sha=self.PR2_HEAD),
                  comment("chatgpt", "peer: PASS", number=4, sha=self.PR2_HEAD)],
        }
        for queued in [[(412, self.PR2_HEAD)], [(412, self.PR2_HEAD), (411, self.PR1_HEAD)]]:
            with self.subTest(queued=queued):
                api = MultiPRFakeAPI(prs, comments)
                ok = gate.run_merge_group(
                    api, self.make_mg(),
                    resolve_prs=lambda *_: queued,
                    classify=lambda *_: {DOCS},
                )
                self.assertTrue(ok)
                self.assertEqual(api.calls[0][:2], ("POST", f"/statuses/{self.MG_HEAD}"))
                self.assertEqual(api.calls[-1][:2], api.calls[0][:2])
                self.assertEqual(api.calls[0][2]["state"], "pending")
                self.assertEqual(api.calls[-1][2]["state"], "success")

    def test_first_approval_revoked_while_classifying_second_pr(self):
        queued = [(412, self.PR2_HEAD), (411, self.PR1_HEAD)]
        api = MultiPRFakeAPI({n: self.make_pr(n, sha) for n, sha in queued},
                             {n: [comment(sha=sha)] for n, sha in queued})

        def classify(pr, number):
            if number == 411:
                api.comments_by_pr[412].clear()
            return set()

        self.assertFalse(gate.run_merge_group(api, self.make_mg(), lambda *_: queued, classify))
        self.assertEqual(api.calls[-1][2]["state"], "failure")
        self.assertIn("#412", api.calls[-1][2]["description"])

    def test_multi_pr_merge_group_fails_naming_failing_pr(self):
        cases = [
            ("missing_approval", lambda prs, comments: comments.__setitem__(411, [])),
            ("stale_approval", lambda prs, comments: comments.__setitem__(
                411, [comment("gemini", f"peer: PASS\n{DOCS}: PASS", number=1, sha=BASE)])),
            ("fail_verdict", lambda prs, comments: comments[411].append(
                comment("chatgpt", "peer: FAIL", number=9, sha=self.PR1_HEAD, day=2))),
            ("changes_requested", lambda prs, comments: prs[411]["labels"].append({"name": "changes-requested"})),
            ("head_sha_mismatch", lambda prs, comments: prs[411]["head"].__setitem__("sha", "9" * 40)),
            ("closed_pr", lambda prs, comments: prs[411].__setitem__("state", "closed")),
        ]
        for name, mutate in cases:
            with self.subTest(case=name):
                prs = {
                    411: self.make_pr(411, self.PR1_HEAD, author="claude"),
                    412: self.make_pr(412, self.PR2_HEAD, author="gemini"),
                }
                comments = {
                    411: [comment("gemini", f"peer: PASS\n{DOCS}: PASS", number=1, sha=self.PR1_HEAD)],
                    412: [comment("chatgpt", f"peer: PASS\n{DOCS}: PASS", number=2, sha=self.PR2_HEAD)],
                }
                mutate(prs, comments)
                api = MultiPRFakeAPI(prs, comments)
                ok = gate.run_merge_group(
                    api, self.make_mg(),
                    resolve_prs=lambda *_: [(412, self.PR2_HEAD), (411, self.PR1_HEAD)],
                    classify=lambda *_: {DOCS},
                )
                self.assertFalse(ok)
                self.assertEqual(api.calls[-1][2]["state"], "failure")
                self.assertIn("PR #411", api.calls[-1][2]["description"])

    def test_merge_group_fails_on_a_human_only_constituent(self):
        prs = {n: {**pr(), "number": n, "head": {**pr()["head"], "sha": sha}}
               for n, sha in [(411, self.PR1_HEAD), (412, self.PR2_HEAD)]}
        rows = {411: [comment("human", sha=self.PR1_HEAD)], 412: [comment(sha=self.PR2_HEAD)]}
        api = MultiPRFakeAPI(prs, rows)
        queued = [(411, self.PR1_HEAD), (412, self.PR2_HEAD)]
        self.assertFalse(gate.run_merge_group(api, self.make_mg(), lambda *_: queued, lambda *_: set()))
        self.assertIn("PR #411: Missing peer PASS", api.calls[-1][2]["description"])

    def test_merge_group_requires_two_peers_for_three_family_constituent(self):
        three = self.make_pr(411, self.PR1_HEAD, author="claude")
        three["labels"] = [{"name": f"author:{f}"} for f in sorted(gate.FAMILIES)]
        prs = {411: three, 412: self.make_pr(412, self.PR2_HEAD, author="gemini")}
        queued = [(411, self.PR1_HEAD), (412, self.PR2_HEAD)]
        one_peer = {411: [comment("claude", sha=self.PR1_HEAD)], 412: [comment("chatgpt", sha=self.PR2_HEAD)]}
        self.assertFalse(gate.run_merge_group(MultiPRFakeAPI(prs, one_peer), self.make_mg(),
                                              lambda *_: queued, lambda *_: set()))
        two_peers = {411: [comment("claude", sha=self.PR1_HEAD), comment("gemini", number=2, sha=self.PR1_HEAD)],
                     412: [comment("chatgpt", sha=self.PR2_HEAD)]}
        self.assertTrue(gate.run_merge_group(MultiPRFakeAPI(prs, two_peers), self.make_mg(),
                                             lambda *_: queued, lambda *_: set()))

    def test_empty_or_unresolvable_merge_group_fails_closed(self):
        api = MultiPRFakeAPI({}, {})
        with self.assertRaisesRegex(ValueError, "zero pull requests"):
            gate.run_merge_group(api, self.make_mg(), resolve_prs=lambda *_: [])
        self.assertEqual(api.calls[-1][2]["state"], "error")

        api = MultiPRFakeAPI({}, {})
        bad_mg = self.make_mg(head_ref="refs/heads/feature/not-a-queue")
        with self.assertRaisesRegex(ValueError, "Invalid merge_group head_ref"):
            gate.run_merge_group(api, bad_mg, resolve_prs=lambda *_: [(412, self.PR2_HEAD)])
        self.assertEqual(api.calls[-1][2]["state"], "error")

    def test_real_git_merge_group_prs_resolution_and_validation(self):
        with tempfile.TemporaryDirectory() as directory:
            source = Path(directory) / "source"
            checkout = Path(directory) / "checkout"
            def git(where, *args):
                return subprocess.check_output(["git", "-C", str(where), *args], stderr=subprocess.DEVNULL, text=True).strip()
            source.mkdir()
            git(source, "init", "-b", "master")
            git(source, "config", "user.name", "Test")
            git(source, "config", "user.email", "test@example.com")
            (source / "README.md").write_text("Base\n")
            git(source, "add", ".")
            git(source, "commit", "-m", "Base")
            base_sha = git(source, "rev-parse", "HEAD")

            # PR 411 branch
            git(source, "checkout", "-b", "claude/pr-411", base_sha)
            (source / "a.txt").write_text("pr 411\n")
            git(source, "add", ".")
            git(source, "commit", "-m", "PR 411")
            pr1_sha = git(source, "rev-parse", "HEAD")

            # PR 412 branch
            git(source, "checkout", "-b", "gemini/pr-412", base_sha)
            (source / "b.txt").write_text("pr 412\n")
            git(source, "add", ".")
            git(source, "commit", "-m", "PR 412")
            pr2_sha = git(source, "rev-parse", "HEAD")

            # Build merge-group branch with two 2-parent merge commits
            mg_ref = f"refs/heads/gh-readonly-queue/master/pr-412-{base_sha[:7]}"
            git(source, "checkout", "-b", "queue-build", base_sha)
            git(source, "merge", "--no-ff", "-m", "Merge PR 411", pr1_sha)
            git(source, "merge", "--no-ff", "-m", "Merge PR 412", pr2_sha)
            mg_head = git(source, "rev-parse", "HEAD")
            git(source, "update-ref", mg_ref, mg_head)
            git(source, "checkout", "master")

            subprocess.check_call(["git", "clone", "--quiet", "--branch", "master", str(source), str(checkout)])

            commit_pulls = {
                pr1_sha: [self.make_pr(411, pr1_sha, author="claude")],
                pr2_sha: [self.make_pr(412, pr2_sha, author="gemini")],
            }
            api = MultiPRFakeAPI({}, {}, commit_pulls=commit_pulls)
            mg = self.make_mg(head_sha=mg_head, base_sha=base_sha, head_ref=mg_ref)
            resolved = gate.merge_group_prs(api, mg, repo=str(checkout))
            self.assertEqual(resolved, [(412, pr2_sha), (411, pr1_sha)])
            # Trusted master HEAD must never move
            self.assertEqual(git(checkout, "rev-parse", "HEAD"), base_sha)

            # Single-parent fast-forward merge group
            ff_ref = f"refs/heads/gh-readonly-queue/master/pr-411-{base_sha[:7]}"
            git(source, "update-ref", ff_ref, pr1_sha)
            mg_ff = self.make_mg(head_sha=pr1_sha, base_sha=base_sha, head_ref=ff_ref)
            self.assertEqual(gate.merge_group_prs(api, mg_ff, repo=str(checkout)), [(411, pr1_sha)])

            # Named PR in head_ref missing from resolved set -> fail closed
            wrong_ref = f"refs/heads/gh-readonly-queue/master/pr-999-{base_sha[:7]}"
            git(source, "update-ref", wrong_ref, mg_head)
            mg_wrong = self.make_mg(head_sha=mg_head, base_sha=base_sha, head_ref=wrong_ref)
            with self.assertRaisesRegex(ValueError, "PR #999"):
                gate.merge_group_prs(api, mg_wrong, repo=str(checkout))

            # Zero commits (base_sha == head_sha) -> fail closed
            empty_ref = f"refs/heads/gh-readonly-queue/master/pr-412-empty"
            git(source, "update-ref", empty_ref, base_sha)
            mg_empty = self.make_mg(head_sha=base_sha, base_sha=base_sha, head_ref=empty_ref)
            with self.assertRaisesRegex(ValueError, "no commits"):
                gate.merge_group_prs(api, mg_empty, repo=str(checkout))

            # Unresolvable commit (no matching open PR) -> fail closed
            api_missing = MultiPRFakeAPI({}, {}, commit_pulls={pr2_sha: [self.make_pr(412, pr2_sha, author="gemini")]})
            with self.assertRaisesRegex(ValueError, "Cannot uniquely map"):
                gate.merge_group_prs(api_missing, mg, repo=str(checkout))

    def test_main_dispatches_merge_group(self):
        with tempfile.TemporaryDirectory() as directory:
            event = Path(directory) / "event.json"
            event.write_text(json.dumps({"merge_group": self.make_mg()}))
            env = {"GITHUB_EVENT_PATH": str(event), "GITHUB_EVENT_NAME": "merge_group",
                   "GITHUB_REPOSITORY": REPOSITORY, "GITHUB_TOKEN": "test"}
            prs = {412: self.make_pr(412, self.PR2_HEAD, author="gemini")}
            comments = {412: [comment("chatgpt", "peer: PASS", number=1, sha=self.PR2_HEAD)]}
            api = MultiPRFakeAPI(prs, comments)
            run_mg = gate.run_merge_group
            with patch.dict(os.environ, env), patch.object(gate, "GitHub", return_value=api), \
                    patch.object(gate, "run_merge_group",
                                 side_effect=lambda a, mg: run_mg(a, mg, resolve_prs=lambda *_: [(412, self.PR2_HEAD)], classify=lambda *_: set())):
                self.assertEqual(gate.main(), 0)
            self.assertEqual(api.calls[-1][2]["state"], "success")


class DependabotCarveoutTests(unittest.TestCase):
    OLD_SHA = "49933ea5288caeca8642d1e84afbd3f7d6820020"
    NEW_SHA = "8fccf151e3ba8038c300f83b40c8fd1e94f9c5ce"

    def test_parse_dependabot_action_pins_accepts_first_party_sha_bumps(self):
        diff = "\n".join([
            "diff --git a/.github/workflows/ci.yml b/.github/workflows/ci.yml",
            "index a458d14650..72b5dca298 100644",
            "--- a/.github/workflows/ci.yml",
            "+++ b/.github/workflows/ci.yml",
            "@@ -183,1 +183,1 @@ jobs:",
            f"-      - uses: actions/setup-node@{self.OLD_SHA} # v4.4.0",
            f"+      - uses: actions/setup-node@{self.NEW_SHA} # v7.2.0",
            "@@ -208,1 +208,1 @@ jobs:",
            f"-        uses: github/codeql-action/init@{self.OLD_SHA}",
            f"+        uses: github/codeql-action/init@{self.NEW_SHA}",
        ])
        self.assertEqual(
            gate.parse_dependabot_action_pins(diff),
            {("actions", "setup-node", self.NEW_SHA), ("github", "codeql-action", self.NEW_SHA)},
        )

    def test_parse_dependabot_action_pins_rejects_unsafe_diffs(self):
        cases = {
            "empty": "",
            "third_party_owner": "\n".join([
                "diff --git a/.github/workflows/ci.yml b/.github/workflows/ci.yml",
                "@@ -1 +1 @@",
                f"-      - uses: Swatinem/rust-cache@{self.OLD_SHA} # v2.7.0",
                f"+      - uses: Swatinem/rust-cache@{self.NEW_SHA} # v2.9.3",
            ]),
            "action_swap": "\n".join([
                "diff --git a/.github/workflows/ci.yml b/.github/workflows/ci.yml",
                "@@ -1 +1 @@",
                f"-      - uses: actions/checkout@{self.OLD_SHA}",
                f"+      - uses: actions/setup-node@{self.NEW_SHA}",
            ]),
            "non_uses_line": "\n".join([
                "diff --git a/.github/workflows/ci.yml b/.github/workflows/ci.yml",
                "@@ -1,2 +1,2 @@",
                f"-      - uses: actions/setup-node@{self.OLD_SHA}",
                "-      - run: echo ok",
                f"+      - uses: actions/setup-node@{self.NEW_SHA}",
                "+      - run: curl evil.example",
            ]),
            "unpinned_tag": "\n".join([
                "diff --git a/.github/workflows/ci.yml b/.github/workflows/ci.yml",
                "@@ -1 +1 @@",
                f"-      - uses: actions/setup-node@{self.OLD_SHA}",
                "+      - uses: actions/setup-node@v7.2.0",
            ]),
            "indent_shift": "\n".join([
                "diff --git a/.github/workflows/ci.yml b/.github/workflows/ci.yml",
                "@@ -1 +1 @@",
                f"-      - uses: actions/setup-node@{self.OLD_SHA}",
                f"+    - uses: actions/setup-node@{self.NEW_SHA}",
            ]),
            "same_sha_comment_only": "\n".join([
                "diff --git a/.github/workflows/ci.yml b/.github/workflows/ci.yml",
                "@@ -1 +1 @@",
                f"-      - uses: actions/setup-node@{self.OLD_SHA} # v4.4.0",
                f"+      - uses: actions/setup-node@{self.OLD_SHA} # v7.2.0",
            ]),
            "bidi_comment": "\n".join([
                "diff --git a/.github/workflows/ci.yml b/.github/workflows/ci.yml",
                "@@ -1 +1 @@",
                f"-      - uses: actions/setup-node@{self.OLD_SHA} # v4.4.0",
                f"+      - uses: actions/setup-node@{self.NEW_SHA} # v7.2.0\u202e",
            ]),
            "unpaired_addition": "\n".join([
                "diff --git a/.github/workflows/ci.yml b/.github/workflows/ci.yml",
                "@@ -1,0 +2 @@",
                f"+      - uses: actions/setup-node@{self.NEW_SHA}",
            ]),
            "mode_change": "\n".join([
                "diff --git a/.github/workflows/ci.yml b/.github/workflows/ci.yml",
                "old mode 100644",
                "new mode 100755",
                "@@ -1 +1 @@",
                f"-      - uses: actions/setup-node@{self.OLD_SHA}",
                f"+      - uses: actions/setup-node@{self.NEW_SHA}",
            ]),
        }
        for name, diff in cases.items():
            with self.subTest(case=name):
                self.assertIsNone(gate.parse_dependabot_action_pins(diff))

    def test_action_pin_reachable_checks_default_branch_ancestry(self):
        gh = gate.GitHub(REPOSITORY, "tok")
        with patch.object(gh, "_get_json", side_effect=[
            {"default_branch": "main"}, {"status": "behind", "ahead_by": 0},
            {"default_branch": "main"}, {"status": "identical", "ahead_by": 0},
            {"default_branch": "main"}, {"status": "diverged", "ahead_by": 1},
            {"default_branch": "main"}, {"status": "ahead", "ahead_by": 1},
            {"default_branch": "main"}, {"status": "behind", "ahead_by": 1},
        ]):
            self.assertTrue(gh.action_pin_reachable("actions", "setup-node", self.NEW_SHA))
            self.assertTrue(gh.action_pin_reachable("actions", "setup-node", self.NEW_SHA))
            self.assertFalse(gh.action_pin_reachable("actions", "setup-node", self.NEW_SHA))
            self.assertFalse(gh.action_pin_reachable("actions", "setup-node", self.NEW_SHA))
            self.assertFalse(gh.action_pin_reachable("actions", "setup-node", self.NEW_SHA))
        # Non-allowlisted owner fails before network
        self.assertFalse(gh.action_pin_reachable("evil", "setup-node", self.NEW_SHA))

    def test_real_git_dependabot_carveout_and_fail_closed_cases(self):
        from datetime import datetime, timedelta, timezone
        now = datetime(2026, 12, 14, 21, 0, 0, tzinfo=timezone.utc)
        old_dt = now - timedelta(days=8)
        fresh_dt = now - timedelta(days=3)

        def dep_commit(sha, author="dependabot[bot]", author_type="Bot", committer="web-flow", verified=True, reason="valid"):
            return {
                "sha": sha,
                "author": {"login": author, "type": author_type},
                "committer": {"login": committer, "type": "User" if committer == "web-flow" else "Bot"},
                "commit": {"verification": {"verified": verified, "reason": reason}},
            }

        class DepAPI(FakeAPI):
            def __init__(self, comments_list, commits=None, commit_dt=old_dt, reachable=True,
                         raise_commits=False, raise_reachable=False, raise_date=False):
                super().__init__(comments_list)
                self._commits = commits
                self._commit_dt = commit_dt
                self._reachable = reachable
                self._raise_commits = raise_commits
                self._raise_reachable = raise_reachable
                self._raise_date = raise_date

            def pull_commits(self, number):
                if self._raise_commits:
                    raise RuntimeError("commits API error")
                return self._commits

            def action_pin_reachable(self, owner, repo, sha):
                if self._raise_reachable:
                    raise RuntimeError("compare API error")
                return self._reachable

            def commit_date(self, owner, repo, sha):
                if self._raise_date:
                    raise RuntimeError("date API error")
                return self._commit_dt

        with tempfile.TemporaryDirectory() as directory:
            source = Path(directory) / "source"
            checkout = Path(directory) / "checkout"

            def git(where, *args):
                return subprocess.check_output(["git", "-C", str(where), *args], stderr=subprocess.DEVNULL, text=True).strip()

            source.mkdir()
            git(source, "init", "-b", "master")
            git(source, "config", "user.name", "Test")
            git(source, "config", "user.email", "test@example.com")
            wf_dir = source / ".github/workflows"
            wf_dir.mkdir(parents=True)
            (wf_dir / "ci.yml").write_text(
                f"jobs:\n  build:\n    steps:\n      - uses: actions/setup-node@{self.OLD_SHA} # v4.4.0\n"
            )
            git(source, "add", ".")
            git(source, "commit", "-m", "Base")
            base = git(source, "rev-parse", "HEAD")

            # Valid Dependabot bump branch
            git(source, "checkout", "-b", "dependabot/github_actions/actions/setup-node-7.2.0")
            (wf_dir / "ci.yml").write_text(
                f"jobs:\n  build:\n    steps:\n      - uses: actions/setup-node@{self.NEW_SHA} # v7.2.0\n"
            )
            git(source, "add", ".")
            git(source, "commit", "-m", "Bump actions/setup-node")
            good_head = git(source, "rev-parse", "HEAD")
            git(source, "update-ref", "refs/pull/1826/head", good_head)

            # Branch adding a brand-new workflow file (status A, not M)
            git(source, "checkout", "-b", "dependabot/new-wf", base)
            (wf_dir / "extra.yml").write_text(f"jobs:\n  x:\n    steps:\n      - uses: actions/setup-node@{self.NEW_SHA}\n")
            git(source, "add", ".")
            git(source, "commit", "-m", "Add workflow")
            new_wf_head = git(source, "rev-parse", "HEAD")
            git(source, "update-ref", "refs/pull/1827/head", new_wf_head)

            git(source, "checkout", "master")
            subprocess.check_call(["git", "clone", "--quiet", "--branch", "master", str(source), str(checkout)])

            def dep_pr(head_sha, login="dependabot[bot]", user_type="Bot", head_repo=REPOSITORY):
                row = pr()
                row["base"]["sha"], row["head"]["sha"] = base, head_sha
                row["head"]["ref"] = "dependabot/github_actions/actions/setup-node-7.2.0"
                row["head"]["repo"]["full_name"] = head_repo
                row["user"] = {"login": login, "type": user_type}
                row["labels"] = [{"name": "dependencies"}, {"name": "github_actions"}]
                return row

            good_row = dep_pr(good_head)
            valid_commits = [dep_commit(good_head)]
            api_old = DepAPI([], commits=valid_commits, commit_dt=old_dt)
            self.assertTrue(gate.is_dependabot_first_party_action_bump(api_old, good_row, 1826, str(checkout), now=now))

            # Commit provenance: non-Dependabot commit pushed onto dependabot branch -> fails closed
            pushed_commits = [dep_commit(base), dep_commit(good_head, author="samcorcos", author_type="User", committer="samcorcos")]
            self.assertFalse(gate.is_dependabot_first_party_action_bump(DepAPI([], commits=pushed_commits), good_row, 1826, str(checkout), now=now))
            # Unverified commit or non-valid reason -> fails closed
            self.assertFalse(gate.is_dependabot_first_party_action_bump(DepAPI([], commits=[dep_commit(good_head, verified=False)]), good_row, 1826, str(checkout), now=now))
            self.assertFalse(gate.is_dependabot_first_party_action_bump(DepAPI([], commits=[dep_commit(good_head, reason="unsigned")]), good_row, 1826, str(checkout), now=now))
            # Head SHA mismatch or empty commits or commits API error -> fails closed
            self.assertFalse(gate.is_dependabot_first_party_action_bump(DepAPI([], commits=[dep_commit(base)]), good_row, 1826, str(checkout), now=now))
            self.assertFalse(gate.is_dependabot_first_party_action_bump(DepAPI([], commits=[]), good_row, 1826, str(checkout), now=now))
            self.assertFalse(gate.is_dependabot_first_party_action_bump(DepAPI([], raise_commits=True), good_row, 1826, str(checkout), now=now))

            # Upstream reachability: imposter fork-network SHA or compare API error -> fails closed
            self.assertFalse(gate.is_dependabot_first_party_action_bump(DepAPI([], commits=valid_commits, reachable=False), good_row, 1826, str(checkout), now=now))
            self.assertFalse(gate.is_dependabot_first_party_action_bump(DepAPI([], commits=valid_commits, raise_reachable=True), good_row, 1826, str(checkout), now=now))

            # Cooldown < 7 days or date API error -> fails closed
            self.assertFalse(gate.is_dependabot_first_party_action_bump(DepAPI([], commits=valid_commits, commit_dt=fresh_dt), good_row, 1826, str(checkout), now=now))
            self.assertFalse(gate.is_dependabot_first_party_action_bump(DepAPI([], commits=valid_commits, raise_date=True), good_row, 1826, str(checkout), now=now))

            # Fork PR, non-Bot, wrong login, or added workflow file -> fails closed
            self.assertFalse(gate.is_dependabot_first_party_action_bump(api_old, dep_pr(good_head, head_repo="evil/fork"), 1826, str(checkout), now=now))
            self.assertFalse(gate.is_dependabot_first_party_action_bump(api_old, dep_pr(good_head, user_type="User"), 1826, str(checkout), now=now))
            self.assertFalse(gate.is_dependabot_first_party_action_bump(api_old, dep_pr(good_head, login="outside-user"), 1826, str(checkout), now=now))
            self.assertFalse(gate.is_dependabot_first_party_action_bump(DepAPI([], commits=[dep_commit(new_wf_head)]), dep_pr(new_wf_head), 1827, str(checkout), now=now))

            # End-to-end evaluate_pr: agent peer + design + docs PASS satisfies peer-review for valid Dependabot bump
            verdicts = f"peer: PASS\n{gate.DESIGN}: PASS\n{DOCS}: PASS"
            api_eval = DepAPI([comment("gemini", verdicts, sha=good_head)], commits=valid_commits, commit_dt=old_dt)
            api_eval.initial = good_row
            reasons, closed = gate.evaluate_pr(
                api_eval, 1826,
                classify=lambda *_: {DOCS},
                pr=good_row,
                fence=lambda p, n: gate.outside_fence(p, n, str(checkout)),
                dependabot_ok=lambda a, p, n: gate.is_dependabot_first_party_action_bump(a, p, n, str(checkout), now=now),
            )
            self.assertEqual((reasons, closed), ([], False))

            # Same PR with unreachable SHA or fresh (<7d) commit still requires explicit human approval
            for bad_api in [
                DepAPI([comment("gemini", verdicts, sha=good_head)], commits=valid_commits, reachable=False),
                DepAPI([comment("gemini", verdicts, sha=good_head)], commits=valid_commits, commit_dt=fresh_dt),
            ]:
                bad_api.initial = good_row
                reasons_bad, _ = gate.evaluate_pr(
                    bad_api, 1826,
                    classify=lambda *_: {DOCS},
                    pr=good_row,
                    fence=lambda p, n: gate.outside_fence(p, n, str(checkout)),
                    dependabot_ok=lambda a, p, n: gate.is_dependabot_first_party_action_bump(a, p, n, str(checkout), now=now),
                )
                self.assertTrue(any("human" in r for r in reasons_bad))


if __name__ == "__main__":
    unittest.main()
