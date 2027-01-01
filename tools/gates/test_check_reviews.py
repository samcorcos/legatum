#!/usr/bin/env python3
"""Tests for the reviewer gate in tools/gates/check.py. Run: python3 tools/gates/test_check_reviews.py"""
import contextlib
import io
import json
import os
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import check  # noqa: E402

TIP = "8d5a6c66cc8e21c322407fcafe02c4f6139f6534"
KINDS = {"code": ["crates/core/src/x.rs"], "copy": ["app/src/data.ts"], "ui": ["app/src/ui/A.tsx"],
         "engine": [], "art": [], "scenario": []}


class Reviews(unittest.TestCase):
    def test_required_reviewers_follow_the_changed_paths(self):
        self.assertEqual([r for _, r, _ in check.required_reviews(KINDS)],
                         ["legatum-docs-reviewer", "legatum-plain-language-reviewer", "legatum-ui-reviewer"])
        docs_only = dict(KINDS, code=[], copy=[], ui=[])
        self.assertEqual(check.required_reviews(docs_only), [])

    def test_art_and_art_related_code_need_the_art_reviewer(self):
        art = dict(KINDS, code=[], copy=[], ui=[], art=["app/src/assets/units/tank.png"])
        self.assertEqual([r for _, r, _ in check.required_reviews(art)], ["legatum-art-reviewer"])
        impact = dict(KINDS, code=["crates/core/src/data.rs"], copy=[], ui=[], artimpact=["crates/core/src/data.rs"])
        self.assertEqual([r for _, r, _ in check.required_reviews(impact)],
                         ["legatum-docs-reviewer", "legatum-art-reviewer"])
        files = ["app/src/unitArt.ts", "app/public/terrain/grass.png", "app/src/unitArt.test.ts"]
        kinds = check.classify(".", "HEAD", "HEAD", files)
        self.assertEqual(kinds["artimpact"], ["app/src/unitArt.ts"])
        self.assertEqual(kinds["art"], ["app/public/terrain/grass.png"])
        native = ["crates/render/src/pieces/art.rs", "crates/render/src/terrain/towns.rs",
                  "crates/render/src/terrain/overlay/mod.rs", "tools/release/app-dist.sh"]
        self.assertEqual(check.classify(".", "HEAD", "HEAD", native)["artimpact"], native)

    def test_map_drawing_code_needs_the_art_reviewer(self):
        drawing = ["crates/render/src/board.rs", "crates/render/src/board/caravans.rs",
                   "crates/render/src/board/ground.wgsl", "crates/render/src/board/stands.txt",
                   "crates/render/src/board/a_new_file.rs"]
        kinds = check.classify(".", "HEAD", "HEAD", drawing)
        self.assertEqual(kinds["artimpact"], drawing)
        self.assertIn("legatum-art-reviewer", [r for _, r, _ in check.required_reviews(kinds)])
        other = ["crates/render/src/files.rs", "crates/render/src/headless.rs", "crates/render/src/work.rs",
                 "crates/render/src/board/pack.rs", "crates/render/src/board/plan_tests.rs",
                 "crates/render/tests/board.rs", "crates/render/examples/render_save.rs", "crates/render/Cargo.toml"]
        self.assertEqual(check.classify(".", "HEAD", "HEAD", other)["artimpact"], [])

    def test_3d_models_need_the_art_reviewer(self):
        models = ["assets/tabletop/unit-gun/manifest.json", "assets/tabletop/unit-gun/mesh.v", "assets/tabletop/unit-gun/paint.webp",
                  "assets/tabletop/unit-gun/poses.f32", "assets/tabletop/a-new-model/new.file"]
        kinds = check.classify(".", "HEAD", "HEAD", models)
        self.assertEqual(kinds["artimpact"], models)
        self.assertIn("legatum-art-reviewer", [r for _, r, _ in check.required_reviews(kinds)])
        other = ["assets/tabletop/README.md", "assets/tabletop/unit-gun/NOTES.md", "tools/art/tabletop/gun.py", "assets/other/x.json"]
        self.assertEqual(check.classify(".", "HEAD", "HEAD", other)["artimpact"], [])

    def test_position_only_branch_uses_fast_scenario_gate(self):
        files = ["scenarios/lab/probe.json", "docs/sim-results/scenarios/probe-baseline.md"]
        kinds = check.classify(".", "HEAD", "HEAD", files)
        self.assertEqual(kinds["scenario"], ["scenarios/lab/probe.json"])
        self.assertEqual(kinds["code"], [])
        self.assertEqual(kinds["copy"], [])

    def test_controls_and_rules_the_advisor_teaches_need_the_advisor_reviewer(self):
        files = ["app/src/map/MapCanvas.tsx", "app/src/ui/Advisor.tsx", "crates/core/src/rules/cities.rs",
                 "app/src/ui/advisor.test.ts", "app/src/ui/DiplomacyPanel.tsx", "crates/ai/src/scripted.rs"]
        kinds = check.classify(".", "HEAD", "HEAD", files)
        self.assertEqual(kinds["advisor"], ["app/src/map/MapCanvas.tsx", "app/src/ui/Advisor.tsx",
                                            "crates/core/src/rules/cities.rs"])
        advisor = dict(KINDS, code=["app/src/ui/Advisor.tsx"], copy=[], ui=[], advisor=["app/src/ui/Advisor.tsx"])
        self.assertEqual([r for _, r, _ in check.required_reviews(advisor)],
                         ["legatum-docs-reviewer", "legatum-advisor-reviewer"])

    def test_what_the_game_says_about_history_needs_the_historian(self):
        files = ["crates/core/src/eras.rs", "crates/core/src/resources.rs", "crates/core/src/calendar.json", "crates/core/src/missions/trees/rome.rs",
                 "app/src/technologyHistory.ts", "app/src/ui/unlockLore.ts", "docs/design/arc-of-history.md"]
        kinds = check.classify(".", "HEAD", "HEAD", files)
        self.assertEqual(kinds["history"], files)
        self.assertIn("legatum-historian-reviewer", [r for _, r, _ in check.required_reviews(kinds)])
        # A game's own record of its turns is not history, nor is a test.
        other = ["crates/core/src/history.rs", "app/src/ui/HistoryChart.tsx", "app/src/technologyHistory.test.ts",
                 "crates/core/src/eras_tests.rs", "crates/core/src/missions/trees/tests.rs",
                 "docs/design/technology-history-sources.md"]
        self.assertEqual(check.classify(".", "HEAD", "HEAD", other)["history"], [])

    def test_only_the_lore_of_a_faction_sheet_needs_the_historian(self):
        sheets = ["app/src/factionSheets.ts"]
        for lines, expected in ((["    lore: 'The Nile flood fed the builders of Egypt.',"], sheets),
                                (["      { strength: 'Ruhr Foundry: +6 Production.' },"], []),
                                (None, sheets)):
            with mock.patch.object(check, "diff_changed_lines", return_value=lines):
                self.assertEqual(check.classify(".", "HEAD", "HEAD", sheets)["history"], expected)

    def test_the_front_door_needs_the_docs_and_art_reviewers(self):
        kinds = check.classify(".", "HEAD", "HEAD", ["README.md", "docs/media/banner.jpg", "docs/learnings/2026-11.md"])
        self.assertEqual(kinds["code"], [])
        self.assertEqual(kinds["front"], ["README.md", "docs/media/banner.jpg"])
        self.assertEqual([r for _, r, _ in check.required_reviews(kinds)],
                         ["legatum-docs-reviewer", "legatum-art-reviewer"])
        docs = check.classify(".", "HEAD", "HEAD", ["docs/learnings/2026-11.md"])
        self.assertEqual(check.required_reviews(docs), [])

    def test_a_comment_must_name_the_reviewer_and_the_head_sha(self):
        reviews = check.required_reviews(KINDS)
        comments = ["legatum-docs-reviewer: PASS at 8d5a6c66c",
                    "legatum-plain-language-reviewer: pass at 1234567",  # an older head
                    "legatum-ui-reviewer verdict for 8d5a6c6: BLOCKER, the panel overflows"]
        status = {k: ok for k, ok, _ in check.comment_status(reviews, comments, TIP)}
        self.assertEqual(status, {"docs": True, "plain": False, "ui": False})

    def test_the_last_matching_comment_decides(self):
        reviews = [("ui", "legatum-ui-reviewer", "UI changed")]
        comments = ["legatum-ui-reviewer: FAIL at 8d5a6c66c", "legatum-ui-reviewer: ship at 8d5a6c66c"]
        self.assertTrue(check.comment_status(reviews, comments, TIP)[0][1])

    def test_comment_files_in_json_and_plain_text(self):
        with tempfile.TemporaryDirectory() as d:
            gh = os.path.join(d, "gh.json")
            with open(gh, "w") as f:
                json.dump({"comments": [{"body": "a"}, {"body": "b"}]}, f)
            self.assertEqual(check.load_comments(gh), ["a", "b"])
            api = os.path.join(d, "api.json")
            with open(api, "w") as f:
                json.dump([{"body": "c"}, "d"], f)
            self.assertEqual(check.load_comments(api), ["c", "d"])
            txt = os.path.join(d, "c.txt")
            with open(txt, "w") as f:
                f.write("one\n\ntwo\n")
            self.assertEqual(check.load_comments(txt), ["one", "two"])

    def test_rule_and_mapgen_changes_need_the_design_reviewer(self):
        files = ["crates/core/src/rules/cities.rs", "crates/core/src/resources/placement.rs", "crates/core/src/lib.rs",
                 "crates/core/src/rules/cities_tests.rs", "crates/ai/src/production.rs", "app/src/ui/A.tsx"]
        kinds = check.classify(".", "HEAD", "HEAD", files)
        self.assertEqual(kinds["design"], ["crates/core/src/rules/cities.rs", "crates/core/src/resources/placement.rs",
                                           "crates/core/src/lib.rs"])
        design = dict(KINDS, code=["crates/core/src/rules/cities.rs"], copy=[], ui=[],
                      design=["crates/core/src/rules/cities.rs"])
        self.assertIn("legatum-design-reviewer", [r for _, r, _ in check.required_reviews(design)])

    def test_mission_unit_and_combat_changes_need_the_design_reviewer(self):
        rules = ["crates/core/src/missions/rome.rs", "crates/core/src/data.rs", "crates/core/src/combat.rs",
                 "crates/core/src/diplomacy.rs", "crates/core/src/diplomacy/pact.rs", "crates/core/src/visibility.rs"]
        files = rules + ["crates/core/src/path.rs", "crates/core/src/view.rs", "crates/ai/src/diplomacy.rs"]
        self.assertEqual(check.classify(".", "HEAD", "HEAD", files)["design"], rules)

    def test_prose_stops_at_closing_quotes(self):
        # Object literals and short quoted identifiers must not match across a closing quote.
        non_prose = [
            "kind: 'Mountains', sprite, scale, tile: i",
            "const a = 'Rome', b = 'Athens', c = 'Sparta', d = 'Carthage', e = 'Egypt';",
            "name: \"Stone\", count: 1, tile: i, next: j",
            "label: `Iron`, x: 1, y: 2, z: 3, w: 4",
            "// Select a tile to found your new city here.",
        ]
        for line in non_prose:
            self.assertFalse(check.adds_prose(({1: line}, {1})), f"unexpected PROSE match: {line}")

        # Real 5+ word sentences inside quotes or JSX text must still match.
        real_prose = [
            "const msg = 'Select a tile to found your city.';",
            "const msg = 'You don\\'t have enough gold to build this.';",
            'const msg = "Move your settler to a fertile river valley.";',
            'const msg = `Your city of ${name} has grown to size ${size}.`;',
            "<p>Click any tile to inspect its yield.</p>",
        ]
        for line in real_prose:
            self.assertTrue(check.adds_prose(({1: line}, {1})), f"expected PROSE match: {line}")

    def test_readme_prose_edit_does_not_require_art_reviewer(self):
        prose_lines = [
            "Legatum is a historical 4X strategy game.",
            '<p align="center"><b><a href="https://playlegatum.com">Play free in your browser</a></b></p>',
            "There is no stable release yet; see [Status](#status).",
        ]
        with mock.patch.object(check, "diff_changed_lines", return_value=prose_lines):
            kinds = check.classify(".", "HEAD", "HEAD", ["README.md"])
        self.assertEqual(kinds["front"], ["README.md"])
        self.assertEqual(kinds["frontmedia"], [])
        self.assertEqual([r for _, r, _ in check.required_reviews(kinds)], ["legatum-docs-reviewer"])

    def test_readme_media_ref_or_front_media_requires_art_reviewer(self):
        for line in [
            "![Banner](docs/media/banner.jpg)",
            '<img src="app/public/og.jpg" alt="Legatum" />',
            "Watch the clip at docs/media/intro.mp4",
            '  <a href="https://playlegatum.com/media/legatum-teaser-v2.mp4">',
            '  <a href="https://example.com/other-clip.webm">',
            "[banner]: https://example.com/banner-v2.png",
            "[banner]: https://cdn.example.com/hero",
        ]:
            with mock.patch.object(check, "diff_changed_lines", return_value=[line]):
                kinds = check.classify(".", "HEAD", "HEAD", ["README.md"])
            self.assertEqual(kinds["frontmedia"], ["README.md"], f"expected frontmedia for: {line}")
            self.assertEqual([r for _, r, _ in check.required_reviews(kinds)],
                             ["legatum-docs-reviewer", "legatum-art-reviewer"])

        # Removed media references (including the real README teaser link) must also trigger art review.
        removed_diff = (
            "diff --git a/README.md b/README.md\n"
            "--- a/README.md\n"
            "+++ b/README.md\n"
            "@@ -15 +14,0 @@\n"
            '-  <a href="https://playlegatum.com/media/legatum-teaser.mp4">\n'
        )
        with mock.patch.object(check, "git", return_value=removed_diff):
            kinds = check.classify(".", "HEAD", "HEAD", ["README.md"])
        self.assertEqual(kinds["frontmedia"], ["README.md"])
        self.assertEqual([r for _, r, _ in check.required_reviews(kinds)],
                         ["legatum-docs-reviewer", "legatum-art-reviewer"])

        # Unreadable diff fails closed to art review.
        with mock.patch.object(check, "diff_changed_lines", return_value=None):
            kinds = check.classify(".", "HEAD", "HEAD", ["README.md"])
        self.assertEqual(kinds["frontmedia"], ["README.md"])

        og = check.classify(".", "HEAD", "HEAD", ["app/public/og.jpg"])
        self.assertEqual(og["frontmedia"], ["app/public/og.jpg"])
        self.assertEqual([r for _, r, _ in check.required_reviews(og)],
                         ["legatum-docs-reviewer", "legatum-ui-reviewer", "legatum-art-reviewer"])

    def test_ci_art_distinct_selector_covers_runtime_and_workflow_inputs(self):
        import re
        ci_path = os.path.join(HERE, "..", "..", ".github", "workflows", "ci.yml")
        with open(ci_path, encoding="utf-8") as f:
            text = f.read()
        m = re.search(r"grep -qE '([^']+)'[^\n]*\n\s+echo \"art=true\"", text)
        self.assertIsNotNone(m, "art-distinct selector not found in ci.yml")
        pat = re.compile(m.group(1))
        for path in [
            "app/src/assets/units/tank.png",
            "app/public/wonders/pyramids.png",
            "tools/art/distinctness.py",
            "app/src/artDistinct.test.ts",
            "app/package.json",
            "app/package-lock.json",
            "app/vite.config.ts",
            "app/vitest.config.ts",
            "app/src/test/setupWasm.ts",
            ".github/workflows/ci.yml",
        ]:
            self.assertIsNotNone(pat.search(path), f"expected art-distinct to run for {path}")
        for path in ["crates/core/src/lib.rs", "README.md", "app/src/ui/TopBar.tsx"]:
            self.assertIsNone(pat.search(path), f"unexpected art-distinct match for {path}")

    def test_a_branch_name_peer_review_refuses_fails_before_the_pull_request(self):
        with tempfile.TemporaryDirectory() as repo:
            def run_git(*args):
                subprocess.run(["git", "-C", repo, "-c", "user.name=t", "-c", "user.email=t@example.com",
                                "-c", "commit.gpgsign=false", *args], check=True, capture_output=True)

            def gate(branch, *flags):
                out = io.StringIO()
                with mock.patch.object(check, "run_checks", return_value=[]), contextlib.redirect_stdout(out):
                    code = check.main([branch, "--repo", repo, "--base", "master", *flags])
                return code, out.getvalue()

            run_git("init", "-b", "master")
            run_git("commit", "--allow-empty", "-m", "base")
            for name in ("t3/task", "fix/task", "claude"):
                run_git("switch", "-c", name)
                for arg in ("HEAD", name):
                    code, out = gate(arg)
                    self.assertEqual(code, 1, name)
                    self.assertIn("branch-name: FAIL", out)
                # A reviewer on such a branch can still check someone else's commit.
                self.assertEqual(gate("master")[0], 0)
                sha = subprocess.run(["git", "-C", repo, "rev-parse", "HEAD"], check=True, capture_output=True, text=True).stdout.strip()
                self.assertEqual(gate(sha)[0], 0)
                # CI and outside contributors use --checks-only; a person's own branch may have any name.
                self.assertEqual(gate("HEAD", "--checks-only")[0], 0)
                self.assertEqual(gate("HEAD", "--skip", "branch-name")[0], 0)
                run_git("switch", "master")
                run_git("branch", "-m", name, "old-" + name.replace("/", "-"))
            for family in sorted(check.FAMILIES):
                run_git("switch", "-c", family + "/task")
                code, out = gate("HEAD")
                self.assertEqual(code, 0)
                self.assertIn("branch-name: PASS", out)
            # A reviewer reading someone else's branch is not told to rename it.
            self.assertEqual(gate("old-t3-task")[0], 0)
            run_git("switch", "--detach")
            code, out = gate("HEAD")
            self.assertEqual(code, 0)
            self.assertIn("branch-name: not checked", out)


if __name__ == "__main__":
    unittest.main()
