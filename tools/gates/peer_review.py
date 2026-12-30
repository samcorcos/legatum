#!/usr/bin/env python3
"""Publish the current-head peer-review commit status, using trusted master code only.

Canonical issue comment (no indentation, quote or Markdown fence):
Legatum review: gemini at <40 lowercase hexadecimal digits>
peer: PASS
legatum-docs-reviewer: PASS

Substantive findings explaining the review.

One or more unique verdict lines are required. Specialist-only comments are valid.
Current comments are the source of truth; edits/deletions revoke their old content.
Model identity is a shared-account convention, not cryptographic attestation.
"""
import json
import os
import re
import subprocess
import sys
from datetime import datetime, timedelta, timezone
from pathlib import Path
from urllib.request import Request, build_opener, HTTPRedirectHandler

import check
import common

FAMILIES = frozenset({"claude", "chatgpt", "gemini"})
TRUSTED_USERS = frozenset({"samcorcos"})
DEPENDABOT_LOGINS = frozenset({"dependabot[bot]"})
DEPENDABOT_COMMITTER_LOGINS = frozenset({"dependabot[bot]", "web-flow"})
FIRST_PARTY_ACTION_OWNERS = frozenset({"actions", "github"})
DEPENDABOT_COOLDOWN_DAYS = 7
ROLES = frozenset(check.REVIEWERS.values()) | {"peer"}
SHA = re.compile(r"[0-9a-f]{40}\Z")
HEADER = re.compile(r"Legatum review: (claude|chatgpt|gemini|human) at ([0-9a-f]{40})\Z")
VERDICT = re.compile(r"([a-z-]+): (PASS|FAIL)\Z")
MERGE_GROUP_REF = re.compile(r"refs/heads/gh-readonly-queue/master/[A-Za-z0-9][A-Za-z0-9._/-]*\Z")
MERGE_GROUP_PR = re.compile(r"/pr-([1-9][0-9]{0,9})(?:-|\Z)")
WORKFLOW_FILE = re.compile(r"^\.github/workflows/[^/]+\.ya?ml\Z")
ACTION_REPO_NAME = re.compile(r"[A-Za-z0-9][A-Za-z0-9_.-]*\Z")
BRANCH_NAME = re.compile(r"[A-Za-z0-9][A-Za-z0-9_./-]*\Z")
PINNED_USES_LINE = re.compile(
    r"^(?P<prefix>[ \t]*(?:-[ \t]+)?uses:[ \t]+)"
    r"(?P<owner>[A-Za-z0-9][A-Za-z0-9-]*)/(?P<repo>[A-Za-z0-9_.-]+)"
    r"(?P<subpath>/[A-Za-z0-9_./-]+)?"
    r"@(?P<sha>[0-9a-f]{40})"
    r"(?:[ \t]+#[\x20-\x7e]*)?\Z")
# An outside pull request may be peer-merged by any agent family, except when it touches these paths:
# CI and repository settings, tools (gates, CI and scripts agents run with credentials), agent configuration, infrastructure, governance and security docs, the principles charters,
# build scripts, dependencies and toolchains, hosted headers, and network or upload code.
# Those always need explicit maintainer approval, however confident the review — with one narrow,
# mechanically verified carve-out: same-repo dependabot[bot] PRs that only bump SHA-pinned
# first-party (`actions/*`, `github/*`) `uses:` lines in existing workflow files to commits at
# least DEPENDABOT_COOLDOWN_DAYS old (#1879).
OUTSIDE_FENCE = re.compile(
    r"^crates/core/rules-changes/|"
    r"^(\.github/|\.claude/|\.cargo/|tools/|infra/|scripts/|docs/ops/|docs/design/principles-of-|app/hosted/"
    r"|app/src/net/|app/src/platform/"
    r"|(SECURITY|CLAUDE|AGENTS|GEMINI)\.md$|\.git(attributes|modules|ignore)$|rust-toolchain(\.toml)?$)"
    r"|(^|/)(Cargo\.(toml|lock)|package(-lock)?\.json|\.npmrc|build\.rs|Makefile|[^/]*\.sh"
    r"|vite[^/]*\.ts|playwright[^/]*\.ts|wrangler\.toml|requirements[^/]*\.txt|pyproject\.toml)$"
    r"|(^|/)[^/]*([Rr]elay|[Ss]ocket|[Uu]pload|[Tt]elemetry)[^/]*$")
DESIGN = "legatum-design-reviewer"
OUTSIDE = frozenset()  # identity() result for an outside PR; declared_families() still names its contributors


class NoRedirect(HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        raise RuntimeError("GitHub API unexpectedly redirected")


class GitHub:
    def __init__(self, repository, token):
        if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9_.-]*/[A-Za-z0-9][A-Za-z0-9_.-]*", repository):
            raise ValueError("Invalid GITHUB_REPOSITORY")
        self.repository = repository
        self.root = f"https://api.github.com/repos/{repository}"
        self.token = token

    def request(self, method, path, data=None):
        if not path.startswith("/") or ".." in path:
            raise ValueError("Invalid API path")
        request = Request(self.root + path, method=method,
                          data=None if data is None else json.dumps(data).encode(), headers={
                              "Authorization": f"Bearer {self.token}",
                              "Accept": "application/vnd.github+json", "Content-Type": "application/json",
                              "X-GitHub-Api-Version": "2022-11-28", "Cache-Control": "no-cache",
                          })
        with build_opener(NoRedirect()).open(request, timeout=30) as response:
            return json.load(response)

    def comments(self, number):
        result = []
        for page in range(1, 1001):
            rows = self.request("GET", f"/issues/{number}/comments?per_page=100&page={page}")
            if not isinstance(rows, list):
                raise ValueError("Invalid comments response")
            result.extend(rows)
            if len(rows) < 100:
                return result
        raise RuntimeError("Comment pagination exceeded its bound")

    def pull_commits(self, number):
        result = []
        for page in range(1, 101):
            rows = self.request("GET", f"/pulls/{number}/commits?per_page=100&page={page}")
            if not isinstance(rows, list):
                raise ValueError("Invalid pull commits response")
            result.extend(rows)
            if len(rows) < 100:
                return result
        raise RuntimeError("Pull commit pagination exceeded its bound")

    def _get_json(self, url):
        request = Request(url, method="GET", headers={
            "Authorization": f"Bearer {self.token}",
            "Accept": "application/vnd.github+json",
            "X-GitHub-Api-Version": "2022-11-28", "Cache-Control": "no-cache",
        })
        with build_opener(NoRedirect()).open(request, timeout=30) as response:
            return json.load(response)

    def action_pin_reachable(self, owner, repo, sha):
        """Return True iff sha is an ancestor of owner/repo's default branch (rejects fork-network imposters)."""
        if (owner not in FIRST_PARTY_ACTION_OWNERS or not ACTION_REPO_NAME.fullmatch(repo)
                or ".." in repo or not SHA.fullmatch(sha)):
            return False
        meta = self._get_json(f"https://api.github.com/repos/{owner}/{repo}")
        default_branch = meta.get("default_branch")
        if not isinstance(default_branch, str) or not BRANCH_NAME.fullmatch(default_branch) or ".." in default_branch:
            return False
        cmp = self._get_json(f"https://api.github.com/repos/{owner}/{repo}/compare/{default_branch}...{sha}")
        return cmp.get("status") in ("behind", "identical") and cmp.get("ahead_by") == 0

    def commit_date(self, owner, repo, sha):
        """Return the latest commit timestamp (max of committer/author) for an allowlisted action SHA."""
        if (owner not in FIRST_PARTY_ACTION_OWNERS or not ACTION_REPO_NAME.fullmatch(repo)
                or ".." in repo or not SHA.fullmatch(sha)):
            return None
        payload = self._get_json(f"https://api.github.com/repos/{owner}/{repo}/git/commits/{sha}")
        dates = []
        for field in ("committer", "author"):
            raw = (payload.get(field) or {}).get("date")
            if isinstance(raw, str) and raw:
                dt = datetime.fromisoformat(raw.replace("Z", "+00:00"))
                if dt.tzinfo is None:
                    return None
                dates.append(dt.astimezone(timezone.utc))
        return max(dates) if dates else None


def pr_number(event_name, event, dispatch=None):
    if event_name == "pull_request_target":
        value = event["pull_request"]["number"]
    elif event_name == "issue_comment":
        if "pull_request" not in event.get("issue", {}):
            return None
        value = event["issue"]["number"]
    elif event_name == "workflow_dispatch":
        value = dispatch or event.get("inputs", {}).get("pr")
    else:
        raise ValueError("Unsupported event")
    if isinstance(value, bool) or not re.fullmatch(r"[1-9][0-9]{0,9}", str(value)):
        raise ValueError("Invalid pull request number")
    return int(value)


def parse_comment(comment):
    if comment.get("user", {}).get("login") not in TRUSTED_USERS:
        return None
    if not isinstance(comment.get("body"), str):
        return None
    lines = comment["body"].replace("\r\n", "\n").split("\n")
    header = HEADER.fullmatch(lines[0]) if lines else None
    if not header or "" not in lines[1:]:
        return None
    separator = lines.index("", 1)
    verdicts = {}
    for line in lines[1:separator]:
        match = VERDICT.fullmatch(line)
        if not match or match[1] not in ROLES or match[1] in verdicts:
            return None
        verdicts[match[1]] = match[2]
    findings = "\n".join(lines[separator + 1:]).strip()
    if not verdicts or not findings:
        return None
    return header[1], header[2], verdicts


def identity(pr, repository):
    """Return the contributors, OUTSIDE for an outside PR, or None when the attribution is missing or inconsistent.

    An `author:human` label declares a person's work: the branch may then have any name, the other
    author labels name every family that helped, and the maintainer confirms it with a human PASS."""
    if pr["base"]["repo"]["full_name"] != repository or pr["base"]["ref"] != "master":
        raise ValueError("Only pull requests targeting this repository's master are supported")
    if not SHA.fullmatch(pr["head"]["sha"]) or not SHA.fullmatch(pr["base"]["sha"]):
        raise ValueError("Invalid commit SHA")
    if ((pr["head"].get("repo") or {}).get("full_name") != repository
            or pr["user"]["login"] not in TRUSTED_USERS):
        return OUTSIDE
    labels = {x["name"] for x in pr["labels"]}
    authors = {label.removeprefix("author:") for label in labels if label.startswith("author:")}
    prefix, separator, suffix = pr["head"]["ref"].partition("/")
    if not authors or not authors <= FAMILIES | {"human"}:
        return None
    if "human" not in authors and (prefix not in authors or not separator or not suffix):
        return None
    return authors


def declared_families(pr):
    """Agent families a PR names in its author labels or branch prefix."""
    names = {x["name"].removeprefix("author:") for x in pr["labels"] if x["name"].startswith("author:")}
    return (names | {pr["head"]["ref"].partition("/")[0]}) & FAMILIES


def evaluate(comments, sha, authors, required, needs_human=False):
    """Every PR needs a peer PASS from an agent family outside `authors`, or from at least two
    distinct agent families on the current head when every family contributed. `needs_human` adds
    the maintainer's PASS to that; a human PASS never replaces it."""
    latest = {}
    for comment in comments:
        parsed = parse_comment(comment)
        if not parsed or parsed[1] != sha:
            continue
        family, _, verdicts = parsed
        # Editing an older comment is a new verdict, rather than retaining its old approval.
        stamp = datetime.fromisoformat(comment["updated_at"].replace("Z", "+00:00"))
        order = (stamp, int(comment["id"]))
        for role, verdict in verdicts.items():
            key = (family, role)
            if key not in latest or order > latest[key][0]:
                latest[key] = (order, verdict)
    failures = [f"{family}/{role}" for (family, role), (_, verdict) in latest.items() if verdict == "FAIL"]
    missing = [role for role in sorted(required) if not any(
        r == role and verdict == "PASS" for (_, r), (_, verdict) in latest.items())]
    peers = {family for (family, role), (_, verdict) in latest.items() if role == "peer" and verdict == "PASS"}
    eligible = FAMILIES - authors
    reasons = []
    if failures:
        reasons.append("Outstanding failures: " + ", ".join(sorted(failures)))
    if missing:
        reasons.append("Missing specialist verdicts: " + ", ".join(missing))
    if not eligible:
        if len(peers & FAMILIES) < 2:
            reasons.append("All agent families contributed; missing peer PASS from at least two different families")
    elif not peers & eligible:
        reasons.append(f"Missing peer PASS from a family that did not contribute ({' or '.join(sorted(eligible))})")
    if needs_human and "human" not in peers:
        reasons.append("Missing human peer PASS from the maintainer")
    return reasons


def strict_git(repo, *args, binary=False):
    args = list(args)
    if args and args[0] == "diff":
        args[1:1] = ["--no-ext-diff", "--no-textconv"]
    result = subprocess.run(["git", "-C", repo, "-c", "core.hooksPath=/dev/null",
                             "-c", "core.quotePath=false", *args], capture_output=True, timeout=90)
    if result.returncode:
        raise RuntimeError(f"git {args[0]} failed")
    return result.stdout if binary else result.stdout.decode("utf-8", "strict")


def review_diff(pr, number, repo="."):
    """Fetch the PR head as data and return (merge_base, head, changed files)."""
    # The workflow checks out trusted master. GitHub's PR base SHA may lag behind it.
    base = strict_git(repo, "rev-parse", "HEAD").strip()
    head = pr["head"]["sha"]
    if not SHA.fullmatch(base) or not SHA.fullmatch(head):
        raise ValueError("Invalid commit SHA")
    ref = f"refs/peer-review/{number}"
    strict_git(repo, "fetch", "--no-tags", "--no-recurse-submodules", "origin",
               f"+refs/pull/{number}/head:{ref}")
    if strict_git(repo, "rev-parse", ref).strip() != head:
        raise ValueError("Pull request head changed during fetch")
    merge_base = strict_git(repo, "merge-base", base, head).strip()
    if not SHA.fullmatch(merge_base):
        raise ValueError("Cannot determine merge base")
    files = strict_git(repo, "diff", "--name-only", "--no-renames", "-z", merge_base, head).split("\0")[:-1]
    if any(not f.isprintable() or '"' in f or "\\" in f for f in files):
        raise ValueError("Unsupported filename in review diff")
    return merge_base, head, files


def outside_fence(pr, number, repo="."):
    """Changed paths that keep an outside PR maintainer-only."""
    return sorted(f for f in review_diff(pr, number, repo)[2] if OUTSIDE_FENCE.search(f))


def parse_dependabot_action_pins(diff_text):
    """Return set of (owner, repo, new_sha) if diff_text only bumps SHA-pinned first-party
    (`actions/*`, `github/*`) `uses:` lines in place; otherwise return None (fail closed)."""
    if not diff_text.strip():
        return None
    pins = set()
    removed, added = [], []

    def flush_hunk():
        if not removed and not added:
            return True
        if len(removed) != len(added):
            return False
        for old_line, new_line in zip(removed, added):
            old_m = PINNED_USES_LINE.fullmatch(old_line)
            new_m = PINNED_USES_LINE.fullmatch(new_line)
            if not old_m or not new_m:
                return False
            if (old_m["prefix"] != new_m["prefix"]
                    or old_m["owner"] != new_m["owner"]
                    or old_m["repo"] != new_m["repo"]
                    or old_m["subpath"] != new_m["subpath"]
                    or ".." in new_m["repo"]
                    or ".." in (new_m["subpath"] or "")
                    or old_m["owner"] not in FIRST_PARTY_ACTION_OWNERS
                    or old_m["sha"] == new_m["sha"]):
                return False
            pins.add((new_m["owner"], new_m["repo"], new_m["sha"]))
        removed.clear()
        added.clear()
        return True

    for line in diff_text.splitlines():
        if line.startswith(("diff --git ", "@@ ")):
            if not flush_hunk():
                return None
            continue
        if line.startswith(("index ", "--- ", "+++ ")):
            continue
        if line.startswith("-"):
            if added:
                if not flush_hunk():
                    return None
            removed.append(line[1:])
        elif line.startswith("+"):
            added.append(line[1:])
        else:
            # Binary files, mode changes, renames, or unexpected diff metadata fail closed.
            return None
    if not flush_hunk() or not pins:
        return None
    return pins


def is_dependabot_first_party_action_bump(api, pr, number, repo=".", now=None):
    """Return True iff pr is a same-repo dependabot[bot] PR whose commits are all signed
    dependabot[bot] commits and whose diff only bumps SHA-pinned first-party (`actions/*`,
    `github/*`) `uses:` lines in existing workflow files to upstream-reachable commits at
    least DEPENDABOT_COOLDOWN_DAYS old. Fails closed on any ambiguity or error."""
    user = pr.get("user") or {}
    if user.get("login") not in DEPENDABOT_LOGINS or user.get("type") != "Bot":
        return False
    if (pr["head"].get("repo") or {}).get("full_name") != api.repository:
        return False
    try:
        commits = api.pull_commits(number)
    except Exception:
        return False
    if not commits or commits[-1].get("sha") != pr["head"]["sha"]:
        return False
    for entry in commits:
        author = entry.get("author") or {}
        committer = entry.get("committer") or {}
        verification = (entry.get("commit") or {}).get("verification") or {}
        if (author.get("login") not in DEPENDABOT_LOGINS
                or author.get("type") != "Bot"
                or committer.get("login") not in DEPENDABOT_COMMITTER_LOGINS
                or verification.get("verified") is not True
                or verification.get("reason") != "valid"):
            return False
    merge_base, head, files = review_diff(pr, number, repo)
    if not files or not all(WORKFLOW_FILE.fullmatch(f) for f in files):
        return False
    status_lines = strict_git(repo, "diff", "--name-status", "--no-renames", merge_base, head).splitlines()
    if len(status_lines) != len(files) or not all(s.startswith("M\t") for s in status_lines):
        return False
    diff_text = strict_git(repo, "diff", "--unified=0", "--no-renames", merge_base, head)
    pins = parse_dependabot_action_pins(diff_text)
    if not pins:
        return False
    cutoff = (now or datetime.now(timezone.utc)) - timedelta(days=DEPENDABOT_COOLDOWN_DAYS)
    for owner, repo_name, new_sha in sorted(pins):
        try:
            if not api.action_pin_reachable(owner, repo_name, new_sha):
                return False
            commit_dt = api.commit_date(owner, repo_name, new_sha)
        except Exception:
            return False
        if commit_dt is None or commit_dt > cutoff:
            return False
    return True


def required_roles(pr, number, repo="."):
    merge_base, head, files = review_diff(pr, number, repo)
    # common.git normally turns errors into empty diffs. In this security gate, errors must raise.
    previous = common.git
    common.git = strict_git
    try:
        kinds = check.classify(repo, merge_base, head, files)
        return {role for _, role, _ in check.required_reviews(kinds)}
    finally:
        common.git = previous


def fingerprint(pr, comments):
    metadata = {key: pr[key] for key in ("state", "draft")}
    metadata["author"] = pr["user"]["login"]
    metadata["labels"] = sorted(label["name"] for label in pr["labels"])
    for side in ("head", "base"):
        metadata[side] = [pr[side]["sha"], pr[side]["ref"], (pr[side].get("repo") or {}).get("full_name")]
    current = sorted((c["id"], c.get("body"), c.get("updated_at"), c.get("user", {}).get("login")) for c in comments)
    return json.dumps([metadata, current], sort_keys=True)


def validate_merge_group(merge_group):
    if not isinstance(merge_group, dict):
        raise ValueError("Invalid merge_group payload")
    head_sha = merge_group.get("head_sha")
    base_sha = merge_group.get("base_sha")
    head_ref = merge_group.get("head_ref")
    base_ref = merge_group.get("base_ref")
    if not isinstance(head_sha, str) or not SHA.fullmatch(head_sha):
        raise ValueError("Invalid merge_group head_sha")
    if not isinstance(base_sha, str) or not SHA.fullmatch(base_sha):
        raise ValueError("Invalid merge_group base_sha")
    if not isinstance(head_ref, str) or not MERGE_GROUP_REF.fullmatch(head_ref) or ".." in head_ref:
        raise ValueError("Invalid merge_group head_ref")
    if base_ref is not None and base_ref != "refs/heads/master":
        raise ValueError("Only merge groups targeting master are supported")
    return head_sha, base_sha, head_ref


def merge_group_prs(api, merge_group, repo="."):
    head_sha, base_sha, head_ref = validate_merge_group(merge_group)
    ref = f"refs/peer-review/merge-group/{head_sha}"
    strict_git(repo, "fetch", "--no-tags", "--no-recurse-submodules", "origin", f"+{head_ref}:{ref}")
    if strict_git(repo, "rev-parse", ref).strip() != head_sha:
        raise ValueError("Merge group head changed during fetch")
    strict_git(repo, "merge-base", "--is-ancestor", base_sha, head_sha)
    lines = [line for line in strict_git(repo, "rev-list", "--first-parent", "--parents",
                                         f"{base_sha}..{head_sha}").splitlines() if line.strip()]
    if not lines:
        raise ValueError("Merge group contains no commits")
    resolved = {}
    for line in lines:
        parts = line.split()
        commit, parents = parts[0], parts[1:]
        if len(parents) == 2:
            target_sha = parents[1]
            require_head_match = True
        elif len(parents) == 1:
            target_sha = commit
            require_head_match = False
        else:
            raise ValueError(f"Unsupported commit parent count in merge group: {commit}")
        if not SHA.fullmatch(target_sha):
            raise ValueError("Invalid commit SHA in merge group")
        pulls = api.request("GET", f"/commits/{target_sha}/pulls?per_page=100")
        if not isinstance(pulls, list):
            raise ValueError("Invalid commit pulls response")
        matches = [
            row for row in pulls
            if row.get("state") == "open"
            and (row.get("base") or {}).get("ref") == "master"
            and ((row.get("base") or {}).get("repo") or {}).get("full_name") == api.repository
            and (not require_head_match or (row.get("head") or {}).get("sha") == target_sha)
        ]
        if len(matches) != 1:
            raise ValueError(f"Cannot uniquely map merge-group commit {target_sha} to an open PR")
        number = matches[0].get("number")
        if isinstance(number, bool) or not isinstance(number, int) or number < 1:
            raise ValueError("Invalid pull request number in commit pulls response")
        if number in resolved:
            if require_head_match and resolved[number] != target_sha:
                raise ValueError(f"Conflicting commits for PR #{number} in merge group")
        else:
            resolved[number] = target_sha
    match = MERGE_GROUP_PR.search(head_ref)
    if match and int(match[1]) not in resolved:
        raise ValueError(f"Merge group ref names PR #{match[1]} which was not resolved from commits")
    return list(resolved.items())


def evaluate_pr(api, number, classify=required_roles, expected_sha=None, pr=None, fence=outside_fence,
                dependabot_ok=is_dependabot_first_party_action_bump, snapshots=None):
    """Evaluate a single PR's approval requirements; returns (reasons, closed)."""
    if pr is None:
        pr = api.request("GET", f"/pulls/{number}")
    if pr["state"] != "open":
        return ["Pull request is not open"], True
    sha = pr["head"]["sha"]
    if not SHA.fullmatch(sha):
        raise ValueError("Invalid PR head")
    if expected_sha is not None and sha != expected_sha:
        return [f"PR head {sha} does not match merge-group commit {expected_sha}"], False
    authors = identity(pr, api.repository)
    labels = {label["name"] for label in pr["labels"]}
    comments = None
    if pr["draft"]:
        reasons = ["Pull request must be ready for review"]
    elif "changes-requested" in labels:
        reasons = ["changes-requested must be resolved before approval"]
    else:
        required = classify(pr, number)
        if authors is OUTSIDE:
            required = set(required) | {DESIGN}  # an outside PR always gets a design verdict
        fenced = fence(pr, number) if authors is OUTSIDE else []
        if fenced and pr["user"]["login"] in DEPENDABOT_LOGINS and dependabot_ok(api, pr, number):
            fenced = []
        comments = api.comments(number)
        reasons = evaluate(comments, sha, declared_families(pr), required,
                           needs_human=bool(fenced) or "author:human" in labels)
        if authors is None:
            reasons.insert(0, "Unclear authorship: use a <family>/<task> branch with an author:<family> label per "
                              "contributor, or add author:human for a person's work")
        if reasons and fenced:
            reasons.append("Outside PR changes maintainer-only paths: " + ", ".join(fenced[:20]))
    # Recheck even when waiting for reviews, so a concurrent close never stamps a failure.
    refreshed = api.request("GET", f"/pulls/{number}")
    closed = refreshed["state"] != "open"
    if not reasons and not closed:
        refreshed_comments = api.comments(number)
        snapshot = fingerprint(pr, comments)
        if snapshot != fingerprint(refreshed, refreshed_comments):
            reasons = ["PR head, metadata or comments changed during evaluation; rerun required"]
        elif snapshots is not None:
            snapshots[number] = snapshot
    return reasons, closed


def publish(api, sha, state, summary):
    # Statuses are append-only. A failed final write leaves pending in force.
    print(summary, flush=True)
    data = {"context": "peer-review", "state": state,
            "description": " ".join(summary.split())[:140]}
    if os.environ.get("GITHUB_RUN_ID"):
        data["target_url"] = (f"https://github.com/{api.repository}/actions/runs/"
                              f"{os.environ['GITHUB_RUN_ID']}")
    api.request("POST", f"/statuses/{sha}", data)


def run(api, number, classify=required_roles, fence=outside_fence):
    pr = api.request("GET", f"/pulls/{number}")
    if pr["state"] != "open":
        print("Closed pull request; no status published.")
        return None
    sha = pr["head"]["sha"]
    if not SHA.fullmatch(sha):
        raise ValueError("Invalid PR head")
    publish(api, sha, "pending", "Checking current peer and specialist verdicts.")
    try:
        reasons, closed = evaluate_pr(api, number, classify=classify, pr=pr, fence=fence)
    except Exception as error:
        publish(api, sha, "error", f"Review evaluation failed: {type(error).__name__}: {error}")
        raise
    if closed:
        publish(api, sha, "error", "Pull request closed during evaluation.")
        return False
    if reasons:
        publish(api, sha, "failure", "\n".join(reasons))
        return False
    publish(api, sha, "success", "Required specialist verdicts and an eligible peer PASS match the exact current head.")
    return True


def run_merge_group(api, merge_group, resolve_prs=merge_group_prs, classify=required_roles, fence=outside_fence):
    if not isinstance(merge_group, dict):
        raise ValueError("Invalid merge_group payload")
    head_sha = merge_group.get("head_sha")
    if not isinstance(head_sha, str) or not SHA.fullmatch(head_sha):
        raise ValueError("Invalid merge_group head_sha")
    publish(api, head_sha, "pending", "Checking peer and specialist verdicts for all queued pull requests.")
    reasons = []
    snapshots = {}
    try:
        validate_merge_group(merge_group)
        prs = resolve_prs(api, merge_group)
        if not prs:
            raise ValueError("Merge group resolved to zero pull requests")
        for number, expected_sha in prs:
            if isinstance(number, bool) or not isinstance(number, int) or number < 1:
                raise ValueError(f"Invalid constituent PR number: {number!r}")
            if not isinstance(expected_sha, str) or not SHA.fullmatch(expected_sha):
                raise ValueError(f"Invalid expected SHA for PR #{number}")
            pr_reasons, closed = evaluate_pr(api, number, classify=classify, expected_sha=expected_sha,
                                             fence=fence, snapshots=snapshots)
            if closed:
                reasons.append(f"PR #{number}: Pull request is not open")
            elif pr_reasons:
                reasons.append(f"PR #{number}: " + "; ".join(pr_reasons))
        # Earlier approvals may have changed while evaluating later PRs.
        if not reasons:
            for number, snapshot in list(snapshots.items())[:-1]:
                current = api.request("GET", f"/pulls/{number}")
                if snapshot != fingerprint(current, api.comments(number)):
                    reasons.append(f"PR #{number} changed during merge group evaluation")
    except Exception as error:
        publish(api, head_sha, "error", f"Merge group review evaluation failed: {type(error).__name__}: {error}")
        raise
    if reasons:
        publish(api, head_sha, "failure", "\n".join(reasons))
        return False
    checked = ", ".join(f"#{number}" for number in snapshots)
    publish(api, head_sha, "success", f"Exact-head peer and specialist verdicts passed for {checked}.")
    return True


def main():
    event = json.loads(Path(os.environ["GITHUB_EVENT_PATH"]).read_text())
    event_name = os.environ["GITHUB_EVENT_NAME"]
    if event_name == "merge_group":
        api = GitHub(os.environ["GITHUB_REPOSITORY"], os.environ["GITHUB_TOKEN"])
        run_merge_group(api, event.get("merge_group"))
        return 0
    number = pr_number(event_name, event, os.environ.get("INPUT_PR"))
    if number is None:
        return 0
    api = GitHub(os.environ["GITHUB_REPOSITORY"], os.environ["GITHUB_TOKEN"])
    run(api, number)
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except Exception as error:
        print(f"peer-review failed: {type(error).__name__}: {error}", file=sys.stderr)
        sys.exit(1)
