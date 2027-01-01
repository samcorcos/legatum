#!/usr/bin/env python3
"""Pre-merge gates for one branch: the deterministic checks, and which reviewers the branch needs.

  tools/gates/check.py <branch> [--repo DIR] [--base REF] [--checks-only] [--skip NAME ...] [--pr-comments FILE]

CI (.github/workflows/ci.yml, job `gates`, and tools/ci/local-ci.sh) runs `--base origin/master --checks-only
--skip art` on every pull request: the deterministic checks only, since the art check needs a browser.

Reviewer gate: each required reviewer posts its verdict as a PR comment that names the reviewer and the head commit
SHA; the merger checks those comments are present for the PR's head before merging. Without --pr-comments this
script lists the reviewers the changed paths require. With --pr-comments FILE (the PR's comments as JSON, e.g.
`gh pr view N --json comments > FILE` or `gh api repos/OWNER/REPO/issues/N/comments > FILE`, or plain text with one
verdict per line) it also checks that each required reviewer has a comment naming it and the branch tip's SHA
(7 or more hex digits); a comment that says FAIL or BLOCK counts as a failed review.

Branch name: without --checks-only, on the branch you have checked out, the name must start with an agent family
(claude/, chatgpt/ or gemini/). peer_review.py refuses any other name on an agent's pull request, and a pull request's
branch cannot be changed. For a person's own work (author:human) or a copy of an outside branch: --skip branch-name.

By changed path:
  every branch            hygiene.py           secrets, personal data, saves, large binaries, dead code markers
  every branch            commit_identity.py   GitHub noreply addresses on the branch's commits carry the right
                                               account number (a mistyped number credits a stranger)
  every branch            public-claims.py     README counts against the code: peoples and their names, eras,
                                               technologies (the docs reviewer checks the other public claims)
  app/src                 e2e-strings.py       browser specs (app/e2e) that still expect a string the branch removes
                                               from the app (pull requests run only the smoke specs)
  crates/core, crates/ai  engine-invariants.py floats, hash-order iteration, unseeded RNG, clocks, render deps,
                                               saved-state changes without a RULES_VERSION bump, stale fixtures
  art assets              art.py               tools/art/distinctness.py --render --check (cached per art tree)
  code                    legatum-docs-reviewer
  player text             legatum-plain-language-reviewer  (the copy files below, or any app/src source line that
                                               adds a sentence)
  position-only branch    scenario.py          only scenarios/lab/*.json plus docs: fast position check
  UI                      legatum-ui-reviewer
  what the advisor teaches  legatum-advisor-reviewer  (controls, turn flow, orders and the rules its advice and
                                               reasons state: ADVISOR_IMPACT; or the advisor itself)
  how the game plays      legatum-design-reviewer  (turn rules, the rules version, map generation, missions, scoring,
                                               combat, economy, diplomacy, fog, eras: DESIGN_IMPACT)
  what the game says about history  legatum-historian-reviewer  (eras, dates, recipes, missions, history articles and
                                               the arc of history: HISTORY)
  art, or art-related code  legatum-art-reviewer  (art files, or the names/kinds/wiring that art depends on:
                                               ART_IMPACT)
  how the map is drawn    legatum-art-reviewer  (crates/render/src/, except tests and the files in MAP_PLUMBING; and
                                               the 3D models in assets/tabletop/)
  public front door       legatum-docs-reviewer (README.md, docs/media/, the link-preview card: FRONT);
                          legatum-art-reviewer also when docs/media/, app/public/og.jpg, or README.md media refs change
Exit 1 when a check fails, or (with --pr-comments) a required review is missing or failed.
"""
import argparse
import importlib.util
import json
import os
import re
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from common import changed_files, diff_added, git  # noqa: E402

FAMILIES = frozenset({"claude", "chatgpt", "gemini"})

# Which reviewer each kind of change needs (CLAUDE.md, "Before merging a PR").
REVIEWERS = {
    "docs": "legatum-docs-reviewer",
    "plain": "legatum-plain-language-reviewer",
    "ui": "legatum-ui-reviewer",
    "art": "legatum-art-reviewer",
    "advisor": "legatum-advisor-reviewer",
    "design": "legatum-design-reviewer",
    "history": "legatum-historian-reviewer",
}

TESTS = re.compile(r"^crates/[^/]+/tests/|_tests\.rs$|/tests\.rs$|^app/e2e/|\.test\.tsx?$|^app/src/test/|/__snapshots__/")
# AI measurement positions are data when the branch changes no other code.
LAB_SCENARIO = re.compile(r"^scenarios/lab/[a-z0-9-]+\.json$")
# Not code: a branch touching only these merges without a docs review.
NON_CODE = re.compile(r"^(?!crates/core/rules-changes/)(?:(docs/|plans/|\.progress/|\.reviews/|\.claude/|\.gitignore$)|.*\.md$)|" + TESTS.pattern)
UI = re.compile(r"^app/src/.*\.(tsx|css)$|^app/src/map/|^app/src/assets/|^app/public/|^app/index\.html$")
COPY = re.compile(r"^app/src/(data|factionSheets|airText|buildLabel|notice|milestones)\.ts$|^app/src/map/labels\.ts$"
                  r"|^app/src/ui/(GuideContent|Tip|TurnReport|PostGameReport|DecisionNotice|EraNotice|ObjectiveSheet)\.tsx$"
                  r"|^app/src/.*(Text|text|Lore|lore|Copy|copy|Tips|tips)\w*\.tsx?$")
# A source line that adds player-facing prose: a string literal or JSX text of five or more words starting with a
# capital letter. Comments are skipped. A false hit only costs a cheap plain-language review.
APP_SOURCE = re.compile(r"^app/src/.*\.tsx?$")
PROSE = re.compile(
    r"(?:[\"`>]\s*[A-Z][a-z']*(?:[ ,;:]+[A-Za-z0-9'$%{}.+-]+){4,}"
    r"|'\s*[A-Z](?:[a-z]|\\')*(?:[ ,;:]+(?:[A-Za-z0-9$%{}.+-]|\\')+){4,})"
)
COMMENT = re.compile(r"^\s*(//|/?\*)")
ENGINE = re.compile(r"^crates/core/(rules-changes/|build\.rs$)|^crates/(core|ai)/(src/|Cargo\.toml$)")
# Cinematics (era films) are art too, though art.py has no video check: the art reviewer watches them.
ART = re.compile(r"^app/src/assets/.*\.(png|svg|jpe?g|webp)$|^app/src/assets/cinematics/|^app/public/(wonders|terrain)/"
                 r"|^tools/art/(distinctness\.(py|json)|render-sets\.mjs)$")
# The public front door: what a visitor sees first (user, 2026-11-22: a generic boxes-and-arrows README diagram merged
# with no reviewer because README.md and docs/ count as docs). Its copy always gets a docs review; its visuals get
# an art review when media files change or README.md adds, edits, or removes image/video/media references.
FRONT = re.compile(r"^README\.md$|^docs/media/|^app/public/og\.jpg$")
FRONT_MEDIA = re.compile(r"^docs/media/|^app/public/og\.jpg$")
MEDIA_REF = re.compile(
    r"!\[|<(?:img|video|picture|source|svg)\b|docs/media/|/media/"
    r"|\.(?:mp4|webm|png|jpe?g|webp|gif|svg|avif|mov)\b"
    r"|^\s*\[[^\]]+\]:\s*\S+",
    re.I,
)
# Code that can make existing art stale or missing: names and kinds of things that have pictures, and the art wiring.
ART_IMPACT = re.compile(r"^crates/core/src/(data|eras|units|buildings|factions?)\.rs$"
                        r"|^app/src/(unitArt|unlockArt|resourceIcons|landmarks|portraits|siegeProps|icons|wonders)\.ts$"
                        r"|^app/src/map/(cityArt|landmarks|improvementArt)\.ts$"
                        r"|^tools/release/app-dist\.sh$")
# How the map looks and moves (#4533: caravans that shrank at town gates merged with no required look). Every file of
# the renderer counts except those that only read files, queue work or draw off screen for tests. If in doubt, leave a
# file out of MAP_PLUMBING. The 3D models count too: their meshes, paint and poses are how units look and move (#4831).
MAP_DRAWING = re.compile(r"^crates/render/src/|^assets/tabletop/(?!.*\.md$)")
MAP_PLUMBING = re.compile(r"^crates/render/src/(files|headless|work|board/pack)\.rs$")


def load(name):
    spec = importlib.util.spec_from_file_location(name.replace("-", "_"), os.path.join(HERE, name + ".py"))
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod

# What the in-game advisor teaches (user, 2026-11-22: "if we change something that affects the tutorial ... we should
# update it before we merge"): its own files, and the code behind the controls it names (click, right-click, keys,
# panels it points at), the turn's decision order, the orders it recommends and the rules its reasons state.
# The advisor reviewer checks each instruction and reason is still true, and that new basics are taught.
ADVISOR_IMPACT = re.compile(r"^app/src/ui/(advisor|Advisor)\w*\.(ts|tsx|css)$|^app/src/ui/(tutorial|Tutorial)\w*\.(ts|tsx|css)$"
                            r"|^app/src/(gameplayKeys|turnFlow|orders|orderDecoding|settlement|automation|store)\.ts$"
                            r"|^app/src/map/(MapCanvas\.tsx|gestures\.ts|screenPos\.ts|settleAdvice\.ts)$"
                            r"|^app/src/ui/(UnitPanel|UnitAction|CityPanel|TechPanel|TopBar|SeatBar|TurnReport|VpTrack)\.tsx$"
                            r"|^crates/core/src/(orders|data|turn|game|view)\.rs$|^crates/core/src/rules/(cities|units|movement|battle)\.rs$"
                            r"|^crates/wasm/src/lib\.rs$")

# How the game plays: the rules version, the turn rules, missions and scoring, unit and building data, combat, economy,
# diplomacy, provinces, resources, fog, eras and map generation. The design reviewer checks the change against the
# principles charters, the pillars and settled decisions (2026-11-26, widened 2026-12-30). AI code is judged by its
# measured games instead.
DESIGN_IMPACT = re.compile(r"^crates/core/rules-changes/|^crates/core/src/(lib|mapgen|goals|scoring|eras|data|combat|diplomacy|economy|industry|provinces"
                           r"|limited_wars|colonies|resources|visibility)\.rs$|^crates/core/src/(missions|diplomacy)/"
                           r"|^crates/core/src/resources/placement\.rs$|^crates/core/src/rules/")

# What the game says about history (Sam, 2026-12-31: "a historian reviewer, like a realism or historian reviewer, that
# actually participates in code review"): the technology tree and its dates, what things are made of, the missions'
# stories, the history articles and lore, and the document they follow.
HISTORY = re.compile(r"^crates/core/src/(eras|calendar|industry|resources)\.rs$|^crates/core/src/calendar\.json$"
                     r"|^crates/core/src/missions/trees/|^app/src/(technology|building|unit|resource|wonder)History\.ts$"
                     r"|^app/src/ui/unlockLore\.ts$|^docs/design/arc-of-history\.md$")
# The faction sheets mostly state rules: only their lore lines are history.
FACTION_SHEETS = "app/src/factionSheets.ts"
LORE = re.compile(r"^\s*lore:")

def classify(repo, base, tip, files=None):
    """{'code','ui','copy','engine','art','artimpact','scenario': [paths]} for BASE..TIP. A branch whose only code is AI measurement
    files is `scenario`: those files are not `code` or `copy` (the scenario check covers them instead)."""
    files = files if files is not None else [p for s, p in changed_files(repo, base, tip)]
    out = {k: [] for k in ("code", "ui", "copy", "engine", "art", "artimpact", "advisor", "design", "history", "scenario",
                           "front", "frontmedia")}
    scen = [f for f in files if f.startswith("scenarios/") and f.endswith(".json")]
    lab_only = bool(scen) and all(LAB_SCENARIO.match(f) for f in files if not NON_CODE.search(f))
    if lab_only:
        out["scenario"] = scen
        scen = []
    prose_candidates = [f for f in files if APP_SOURCE.match(f) and not TESTS.search(f) and not COPY.search(f)]
    added = diff_added(repo, base, tip) if scen or prose_candidates else {}
    for f in files:
        test = bool(TESTS.search(f))
        if lab_only and f in out["scenario"]:
            continue
        if not NON_CODE.search(f):
            out["code"].append(f)
        if UI.search(f) and not test:
            out["ui"].append(f)
        if (COPY.search(f) and not test) or (f in prose_candidates and adds_prose(added.get(f, ({}, set())))):
            out["copy"].append(f)
        if (ENGINE.search(f) and not test) or f.startswith(("crates/wasm/tests/fixtures/", "app/e2e/saves/", "app/src/test/fixtures/")):
            out["engine"].append(f)
        if ART.search(f):
            out["art"].append(f)
        if (ART_IMPACT.search(f) or (MAP_DRAWING.search(f) and not MAP_PLUMBING.search(f))) and not test:
            out["artimpact"].append(f)
        if ADVISOR_IMPACT.search(f) and not test:
            out["advisor"].append(f)
        if DESIGN_IMPACT.search(f) and not test:
            out["design"].append(f)
        if (HISTORY.search(f) and not test) or (f == FACTION_SHEETS and changes_lore(diff_changed_lines(repo, base, tip, f))):
            out["history"].append(f)
        if FRONT.search(f):
            out["front"].append(f)
        if FRONT_MEDIA.search(f) or (f == "README.md" and changes_media_ref(diff_changed_lines(repo, base, tip, f))):
            out["frontmedia"].append(f)
    return out


def adds_prose(entry):
    """Whether a file's added lines (a diff_added entry) include a player-facing sentence."""
    lines, added = entry
    return any(PROSE.search(lines[n]) and not COMMENT.match(lines[n]) for n in added)


def diff_changed_lines(repo, base, tip, path):
    """Added and removed line texts for PATH in BASE..TIP, or None if the diff could not be read."""
    out = git(repo, "diff", "-U0", "--no-renames", "--no-color", "--no-ext-diff", base, tip, "--", path)
    if out is None:
        return None
    changed = []
    for line in out.split("\n"):
        if line.startswith(("+++ ", "--- ")):
            continue
        if line.startswith(("+", "-")):
            changed.append(line[1:])
    return changed


def changes_media_ref(lines):
    """Whether any added or removed line touches an image, video, or media reference (fail-closed if None)."""
    return lines is None or any(MEDIA_REF.search(line) for line in lines)


def changes_lore(lines):
    """Whether any added or removed line is a faction's lore (fail-closed if None)."""
    return lines is None or any(LORE.search(line) for line in lines)


def run_checks(repo, base, tip, kinds, skip, land):
    """[(check name, seconds, [finding lines])] for the deterministic checks the changed paths call for. LAND is the
    ref the branch lands on (CI has origin/master and no local master): the checks read master's rules there."""
    plan = [("hygiene", lambda: load("hygiene").check(repo, base, tip, rules_ref=land)[0]),
            ("public-claims", lambda: load("public-claims").check(repo, tip)),
            ("commit-identity", lambda: load("commit_identity").check(repo, base, tip))]
    if any(f.startswith("app/src/") for f in kinds["code"]):
        plan.append(("e2e-strings", lambda: load("e2e-strings").check(repo, base, tip)))
    if kinds["engine"]:
        plan.append(("engine-invariants", lambda: load("engine-invariants").check(repo, base, tip)[0]))
    if kinds["art"]:
        plan.append(("art", lambda: load("art").check(repo, tip)))
    if kinds["scenario"]:
        plan.append(("scenario", lambda: load("scenario").check(repo, tip, kinds["scenario"], land)))
    plan = [(name, fn) for name, fn in plan if name not in skip]
    results = []
    for name, fn in plan:
        t = time.time()
        findings = fn()
        results.append((name, time.time() - t, findings))
    return results


def branch_name(repo, branch):
    """[finding lines] when BRANCH is the checked-out branch and its name would be refused by peer_review.identity(),
    or None when there is no name to judge: a detached HEAD, a SHA or another branch."""
    current = (git(repo, "symbolic-ref", "--short", "-q", "HEAD") or "").strip()
    if not current or branch not in ("HEAD", current):
        return None
    if "/" in current and current.partition("/")[0] in FAMILIES:
        return []
    return [f"{current}: the peer-review check will refuse a pull request from this branch, and its branch cannot be "
            "changed later. Before you push, run `git switch -c <family>/<task>` with your own family ("
            + ", ".join(sorted(FAMILIES)) + "). If you are reviewing someone else's commit, pass its SHA instead of HEAD. "
            "For a person's own work or an outside branch, use --skip branch-name"]


def required_reviews(kinds):
    """[(kind, reviewer agent, why)] for the reviews the changed paths call for."""
    out = []
    front = kinds.get("front", [])
    front_media = kinds.get("frontmedia", [])
    if kinds["code"] or front:
        out.append(("docs", REVIEWERS["docs"], "code changed" if kinds["code"] else
                    "public front door changed: " + ", ".join(front[:4])))
    if kinds["copy"]:
        # Player text (user, 2026-11-21): a card says the short rule, the Guide holds the detail, in plain words.
        out.append(("plain", REVIEWERS["plain"], "player text changed: " + ", ".join(kinds["copy"][:4])))
    if kinds["ui"]:
        out.append(("ui", REVIEWERS["ui"], "UI changed"))
    if kinds["art"] or kinds.get("artimpact") or front_media:
        # Art, changes that may make art stale, how the map is drawn, and the front door's images and clips (user,
        # 2026-11-22): the art reviewer judges them all.
        out.append(("art", REVIEWERS["art"], "art, art-related code, map drawing or front-door media changed: "
                    + ", ".join((kinds["art"] + kinds.get("artimpact", []) + front_media)[:4])))
    if kinds.get("advisor"):
        # The advisor teaches controls and rules: a change to them updates the advisor before merge (user, 2026-11-22).
        out.append(("advisor", REVIEWERS["advisor"], "what the advisor teaches may have changed: "
                    + ", ".join(kinds["advisor"][:4])))
    if kinds.get("design"):
        out.append(("design", REVIEWERS["design"], "how the game plays may have changed: "
                    + ", ".join(kinds["design"][:4])))
    if kinds.get("history"):
        out.append(("history", REVIEWERS["history"], "what the game says about history may have changed: "
                    + ", ".join(kinds["history"][:4])))
    return out


def load_comments(path):
    """Comment bodies from a PR comments file: JSON (a list of strings or of objects with `body`, or an object with
    a `comments` list, as `gh pr view --json comments` writes) or plain text (each line is one comment)."""
    with open(path, encoding="utf-8") as f:
        text = f.read()
    try:
        data = json.loads(text)
    except ValueError:
        return [ln for ln in text.splitlines() if ln.strip()]
    if isinstance(data, dict):
        data = data.get("comments", [])
    bodies = []
    for c in data if isinstance(data, list) else []:
        body = c.get("body", "") if isinstance(c, dict) else c
        if isinstance(body, str):
            bodies.append(body)
    return bodies


SHA = re.compile(r"\b[0-9a-f]{7,40}\b")
FAILED = re.compile(r"\b(FAIL(ED|S)?|BLOCK(ED|S|ER)?)\b", re.I)


def comment_status(reviews, comments, tip):
    """[(kind, ok, message)]: a review counts when a comment names its reviewer and a prefix of TIP; the last such
    comment decides, and one that says FAIL or BLOCK is a failed review."""
    out = []
    for kind, reviewer, why in reviews:
        last = None
        for body in comments:
            if reviewer in body and any(tip.startswith(m) for m in SHA.findall(body.lower())):
                last = body
        if last is None:
            out.append((kind, False, f"no PR comment from {reviewer} naming {tip[:9]} ({why})"))
        elif FAILED.search(last):
            out.append((kind, False, f"{reviewer} reported a failure at {tip[:9]}"))
        else:
            out.append((kind, True, ""))
    return out


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("branch")
    ap.add_argument("--repo", default=".")
    ap.add_argument("--base", default="refs/heads/master", help="ref the branch lands on (CI: origin/master)")
    ap.add_argument("--checks-only", action="store_true", help="skip the reviewer requirements")
    ap.add_argument("--skip", action="append", default=[], help="a check to leave out (e.g. art)")
    ap.add_argument("--pr-comments", metavar="FILE", help="the PR's comments; check each required reviewer's verdict")
    a = ap.parse_args(argv)
    tip = (git(a.repo, "rev-parse", "--verify", "-q", a.branch + "^{commit}") or "").strip()
    base = (git(a.repo, "merge-base", a.base, tip) or "").strip() if tip else ""
    if not tip or not base:
        print(f"cannot resolve {a.branch} or its merge base with {a.base}", file=sys.stderr)
        return 2
    kinds = classify(a.repo, base, tip)
    checks = run_checks(a.repo, base, tip, kinds, set(a.skip), a.base)
    if not a.checks_only and "branch-name" not in a.skip:
        named = branch_name(a.repo, a.branch)
        if named is not None:
            checks.insert(0, ("branch-name", 0.0, named))
        elif a.branch == "HEAD":
            print("branch-name: not checked (HEAD is detached)")
    reviews = [] if a.checks_only else required_reviews(kinds)
    bad = 0
    for name, secs, findings in checks:
        print(f"{name}: {'PASS' if not findings else 'FAIL'} ({secs:.1f} s)")
        for f in findings:
            print("  " + f)
        bad += bool(findings)
    if a.checks_only:
        print("reviews: not checked (--checks-only)")
    elif not reviews:
        print("reviews: none needed (" + ("scenario files only, the scenario check stands in" if kinds["scenario"] else
                                          "docs or tests only" if not kinds["code"] else "") + ")")
    else:
        print("reviewers required: " + ", ".join(r for _, r, _ in reviews)
              + f" (verdicts as PR comments naming {tip[:9]})")
        if a.pr_comments:
            for kind, ok, msg in comment_status(reviews, load_comments(a.pr_comments), tip):
                print(f"{kind} review: {'ok' if ok else 'MISSING'}{' (' + msg + ')' if msg else ''}")
                bad += not ok
        else:
            for kind, reviewer, why in reviews:
                print(f"  {reviewer}: {why}")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
