#!/usr/bin/env python3
"""Auto-clear stale `needs-human` labels on master pushes and PR updates.

Runs only trusted default-branch code. Never checks out or executes PR head code;
treats all PR metadata and comments as untrusted data.

Fail-closed state transitions:
- `push` to `refs/heads/master`:
  Inspect open, non-draft PRs targeting `master` that currently have `needs-human`.
  Fetch individual PR mergeability (retrying briefly while GitHub computes
  `mergeable == null` / `mergeable_state == "unknown"`). If the live PR is
  `mergeable is False` and `mergeable_state == "dirty"`, classify the latest
  trusted non-conflict-notice comment for the current `head.sha`:
  - `decision-hold` (any explicit design/product/decision hold phrasing):
    always preserve `needs-human` (decision holds take precedence, even when
    `ci-ok` is green).
  - `ci-approval` (active `Legatum ci-approval: <head_sha>` marker):
    eligible for conflict auto-clear.
  - `merge-ready` (explicit merge-ready handoff referencing `<head_sha>` with
    no decision-hold phrasing, AND `ci-ok` is `success` on `<head_sha>`):
    eligible for conflict auto-clear.
  - `unknown` (no established merge-ready or CI-approval handoff on `<head_sha>`):
    fail closed and preserve `needs-human`, even when `ci-ok` is green.
  Before mutating, re-fetch live PR state and comments and abort if the PR is no
  longer open/non-draft/targeting `master`, moved to a different `head.sha`,
  lost `needs-human`, is no longer dirty, or changed handoff classification.
  When still eligible:
  - remove `needs-human` (and unassign `samcorcos` if assigned),
  - add `changes-requested` (if not already present),
  - post a concise, deduplicated conflict notice (`Legatum conflict-notice: <head_sha>`).
- `pull_request_target` (`synchronize`):
  Bind invalidation to the synchronize event's target head SHA (`after` /
  `pull_request.head.sha`). If the live PR has already advanced to a newer
  `head.sha`, or if a fresh trusted handoff/CI-approval/decision comment already
  exists for the live `head.sha` (referencing `head.sha` or posted after the
  synchronize event's `pull_request.updated_at`), preserve `needs-human`.
  Re-fetch live PR state and comments immediately before mutating, then remove
  `needs-human` (and unassign `samcorcos` if assigned).
"""
import json
import os
import re
import sys
import time
from datetime import datetime, timezone
from pathlib import Path
from urllib.error import HTTPError
from urllib.parse import quote
from urllib.request import HTTPRedirectHandler, Request, build_opener

SHA = re.compile(r"[0-9a-f]{40}\Z")
HEX_TOKEN = re.compile(r"(?<![0-9a-fA-F])[0-9a-fA-F]{7,40}(?![0-9a-fA-F])")
REPO = re.compile(r"[A-Za-z0-9][A-Za-z0-9_.-]*/[A-Za-z0-9][A-Za-z0-9_.-]*\Z")
POS_INT = re.compile(r"[1-9][0-9]{0,18}\Z")
CI_APPROVAL = re.compile(r"Legatum ci-approval: ([0-9a-f]{40})(?: run=([1-9][0-9]{0,18}))?\Z")
CONFLICT_NOTICE = re.compile(r"Legatum conflict-notice: ([0-9a-f]{40})\Z")
DESIGN_HOLD_RE = re.compile(
    r"\b(?:"
    r"(?:design|product|policy|scope|architecture)\s+(?:decision|hold|question|call)"
    r"|decision\s+hold"
    r"|whether\s+to\s+(?:adopt|accept|reject|keep|ship|include|add|remove)"
    r"|adopt\s*(?:/|or)\s*reject"
    r"|should\s+we\s+(?:adopt|accept|reject|keep|ship|include|add|remove)"
    r"|(?:needs|awaiting|holding\s+for|pausing\s+for)\s+(?:a\s+)?(?:human|maintainer)?\s*(?:design|product|policy|scope)?\s*decision"
    r"|(?:human|maintainer)\s+decision\s+on"
    r")\b",
    re.IGNORECASE,
)
MERGE_READY_RE = re.compile(
    r"\b(?:"
    r"ready\s+for\s+(?:your\s+|human\s+|maintainer\s+)?(?:independent\s+review\s+and\s+)?merge(?:\s+decision)?"
    r"|ready\s+to\s+merge"
    r"|recommends?\s+merg(?:e|ing)"
    r"|recommendation:\s*merge"
    r"|merge[- ]ready"
    r")\b",
    re.IGNORECASE,
)
TRUSTED_ASSOCIATIONS = frozenset({"OWNER", "MEMBER", "COLLABORATOR"})
BOT_LOGINS = frozenset({"github-actions[bot]"})
MAINTAINER = "samcorcos"
CI_OK_CHECK = "ci-ok"
DEFAULT_MAX_MERGEABLE_ATTEMPTS = 4
DEFAULT_RETRY_DELAY_S = 6.0


class NoRedirect(HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        raise RuntimeError("GitHub API unexpectedly redirected")


class GitHub:
    def __init__(self, repository, token):
        if not REPO.fullmatch(repository):
            raise ValueError("Invalid GITHUB_REPOSITORY")
        self.repository = repository
        self.root = f"https://api.github.com/repos/{repository}"
        self.token = token

    def request(self, method, path, data=None, allow_404=False):
        if not path.startswith("/") or ".." in path:
            raise ValueError("Invalid API path")
        req = Request(
            self.root + path,
            method=method,
            data=None if data is None else json.dumps(data).encode(),
            headers={
                "Authorization": f"Bearer {self.token}",
                "Accept": "application/vnd.github+json",
                "Content-Type": "application/json",
                "X-GitHub-Api-Version": "2022-11-28",
                "Cache-Control": "no-cache",
            },
        )
        try:
            with build_opener(NoRedirect()).open(req, timeout=30) as response:
                raw = response.read()
                return json.loads(raw) if raw else None
        except HTTPError as error:
            if allow_404 and error.code == 404:
                return None
            raise

    def open_pulls(self):
        result = []
        for page in range(1, 101):
            rows = self.request("GET", f"/pulls?state=open&per_page=100&page={page}")
            if not isinstance(rows, list):
                raise ValueError("Invalid pulls response")
            result.extend(rows)
            if len(rows) < 100:
                return result
        raise RuntimeError("Open pulls pagination exceeded its bound")

    def pull(self, number):
        data = self.request("GET", f"/pulls/{number}")
        if not isinstance(data, dict):
            raise ValueError("Invalid pull response")
        return data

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

    def check_runs(self, sha, check_name):
        if not SHA.fullmatch(sha):
            raise ValueError("Invalid commit SHA")
        encoded = quote(check_name, safe="")
        data = self.request("GET", f"/commits/{sha}/check-runs?check_name={encoded}&per_page=100")
        if not isinstance(data, dict) or not isinstance(data.get("check_runs"), list):
            raise ValueError("Invalid check-runs response")
        return data["check_runs"]

    def remove_label(self, number, label):
        encoded = quote(label, safe="")
        return self.request("DELETE", f"/issues/{number}/labels/{encoded}", allow_404=True)

    def add_labels(self, number, labels):
        return self.request("POST", f"/issues/{number}/labels", {"labels": list(labels)})

    def remove_assignees(self, number, assignees):
        return self.request("DELETE", f"/issues/{number}/assignees", {"assignees": list(assignees)})

    def create_comment(self, number, body):
        return self.request("POST", f"/issues/{number}/comments", {"body": body})


def parse_positive_int(value, name):
    if isinstance(value, bool) or value is None:
        raise ValueError(f"Invalid {name}")
    text = str(value)
    if not POS_INT.fullmatch(text):
        raise ValueError(f"Invalid {name}")
    return int(text)


def extract_labels(pr):
    return {
        label["name"]
        for label in pr.get("labels", [])
        if isinstance(label, dict) and isinstance(label.get("name"), str)
    }


def extract_assignees(pr):
    return {
        user["login"]
        for user in pr.get("assignees", [])
        if isinstance(user, dict) and isinstance(user.get("login"), str)
    }


def _iter_unfenced_lines(body):
    if not isinstance(body, str):
        return
    in_fence = None
    for line in body.replace("\r\n", "\n").split("\n"):
        stripped = line.lstrip()
        if stripped.startswith("```") or stripped.startswith("~~~"):
            fence = stripped[:3]
            if in_fence is None:
                in_fence = fence
            elif in_fence == fence:
                in_fence = None
            continue
        if in_fence is not None:
            continue
        yield line


def parse_ci_approval_marker(body):
    matches = []
    for line in _iter_unfenced_lines(body):
        match = CI_APPROVAL.fullmatch(line)
        if match:
            run_id = int(match[2]) if match[2] is not None else None
            matches.append((match[1], run_id))
    if len(matches) != 1:
        return None
    return matches[0]


def parse_conflict_notice_marker(body):
    matches = []
    for line in _iter_unfenced_lines(body):
        match = CONFLICT_NOTICE.fullmatch(line)
        if match:
            matches.append(match[1])
    if len(matches) != 1:
        return None
    return matches[0]


def is_trusted_comment(comment, repository):
    if not isinstance(comment, dict):
        return False
    owner = repository.split("/", 1)[0]
    login = (comment.get("user") or {}).get("login")
    assoc = comment.get("author_association")
    return login == owner or assoc in TRUSTED_ASSOCIATIONS


def is_bot_or_trusted_comment(comment, repository):
    if is_trusted_comment(comment, repository):
        return True
    if not isinstance(comment, dict):
        return False
    login = (comment.get("user") or {}).get("login")
    return login in BOT_LOGINS


def parse_iso_timestamp(value):
    if not isinstance(value, str) or not value:
        return None
    try:
        stamp = datetime.fromisoformat(value.replace("Z", "+00:00"))
    except ValueError:
        return None
    if stamp.tzinfo is None:
        return stamp.replace(tzinfo=timezone.utc)
    return stamp


def comment_order(comment):
    stamp = parse_iso_timestamp(comment.get("updated_at") or comment.get("created_at"))
    if stamp is None:
        stamp = datetime.min.replace(tzinfo=timezone.utc)
    return stamp, parse_positive_int(comment.get("id"), "comment.id")


def references_head_sha(text, head_sha):
    if not isinstance(text, str) or not SHA.fullmatch(head_sha):
        return False
    target = head_sha.lower()
    for match in HEX_TOKEN.finditer(text):
        if target.startswith(match.group(0).lower()):
            return True
    return False


def classify_current_handoff(comments, repository, head_sha):
    trusted = [
        c
        for c in comments
        if is_trusted_comment(c, repository)
        and parse_conflict_notice_marker(c.get("body")) is None
    ]
    if not trusted:
        return "unknown"
    latest = max(trusted, key=comment_order)
    body = latest.get("body")
    unfenced = "\n".join(_iter_unfenced_lines(body))
    if DESIGN_HOLD_RE.search(unfenced):
        return "decision-hold"
    marker = parse_ci_approval_marker(body)
    if marker is not None and marker[0] == head_sha:
        return "ci-approval"
    if references_head_sha(unfenced, head_sha) and MERGE_READY_RE.search(unfenced):
        return "merge-ready"
    return "unknown"


def has_fresh_current_head_handoff(comments, repository, head_sha, event_updated_at):
    for comment in comments:
        if not is_trusted_comment(comment, repository):
            continue
        body = comment.get("body")
        if parse_conflict_notice_marker(body) is not None:
            continue
        marker = parse_ci_approval_marker(body)
        if marker is not None and marker[0] == head_sha:
            return True
        unfenced = "\n".join(_iter_unfenced_lines(body))
        if references_head_sha(unfenced, head_sha):
            return True
        if event_updated_at is not None:
            comment_ts = parse_iso_timestamp(
                comment.get("updated_at") or comment.get("created_at")
            )
            if comment_ts is not None and comment_ts > event_updated_at:
                return True
    return False


def has_conflict_notice(comments, repository, head_sha):
    for comment in comments:
        if not is_bot_or_trusted_comment(comment, repository):
            continue
        if parse_conflict_notice_marker(comment.get("body")) == head_sha:
            return True
    return False


def ci_ok_passed(api, head_sha):
    runs = [
        run
        for run in api.check_runs(head_sha, CI_OK_CHECK)
        if isinstance(run, dict) and run.get("name") == CI_OK_CHECK
    ]
    if not runs:
        return False
    latest = max(runs, key=lambda run: int(run.get("id", 0)))
    return latest.get("status") == "completed" and latest.get("conclusion") == "success"


def is_master_target_pr(pr, repository):
    if not isinstance(pr, dict):
        return False
    if pr.get("state") != "open":
        return False
    base = pr.get("base") or {}
    if base.get("ref") != "master":
        return False
    if (base.get("repo") or {}).get("full_name") != repository:
        return False
    return True


def _extract_dirty_needs_human_head(pr, repository, expected_head_sha=None):
    if not is_master_target_pr(pr, repository) or pr.get("draft"):
        return None
    if "needs-human" not in extract_labels(pr):
        return None
    if pr.get("mergeable") is not False or pr.get("mergeable_state") != "dirty":
        return None
    head_sha = (pr.get("head") or {}).get("sha")
    if not isinstance(head_sha, str) or not SHA.fullmatch(head_sha):
        return None
    if expected_head_sha is not None and head_sha != expected_head_sha:
        return None
    return head_sha


def _matches_live_synchronize_pr(pr, repository, expected_head_sha):
    if not isinstance(pr, dict) or pr.get("state") != "open":
        return False
    if ((pr.get("base") or {}).get("repo") or {}).get("full_name") != repository:
        return False
    if "needs-human" not in extract_labels(pr):
        return False
    head_sha = (pr.get("head") or {}).get("sha")
    return isinstance(head_sha, str) and head_sha == expected_head_sha


def _extract_synchronize_head_sha(event, pr):
    event_after = event.get("after")
    pr_head_sha = (pr.get("head") or {}).get("sha")
    if event_after is not None:
        if not isinstance(event_after, str) or not SHA.fullmatch(event_after):
            return None
        if pr_head_sha is not None and pr_head_sha != event_after:
            return None
        event_head_sha = event_after
    else:
        if not isinstance(pr_head_sha, str) or not SHA.fullmatch(pr_head_sha):
            return None
        event_head_sha = pr_head_sha

    event_before = event.get("before")
    if isinstance(event_before, str) and SHA.fullmatch(event_before) and event_before == event_head_sha:
        return None
    return event_head_sha


def fetch_mergeable_pr(
    api,
    number,
    *,
    max_attempts=DEFAULT_MAX_MERGEABLE_ATTEMPTS,
    retry_delay_s=DEFAULT_RETRY_DELAY_S,
    sleep_fn=time.sleep,
):
    if max_attempts < 1:
        raise ValueError("max_attempts must be >= 1")
    pr = None
    for attempt in range(max_attempts):
        pr = api.pull(number)
        if pr.get("state") != "open" or pr.get("draft"):
            return pr
        mergeable = pr.get("mergeable")
        mergeable_state = pr.get("mergeable_state")
        if mergeable is not None and mergeable_state != "unknown":
            return pr
        if attempt + 1 < max_attempts and retry_delay_s > 0:
            sleep_fn(retry_delay_s)
    return pr


def conflict_notice_body(head_sha):
    return (
        f"Legatum conflict-notice: {head_sha}\n\n"
        f"Clearing `needs-human` and adding `changes-requested` because `master` advanced "
        f"and this PR now has merge conflicts at `{head_sha[:12]}`. "
        f"Please rebase onto `origin/master` so CI and review can proceed."
    )


def handle_master_push(
    api,
    event,
    *,
    max_attempts=DEFAULT_MAX_MERGEABLE_ATTEMPTS,
    retry_delay_s=DEFAULT_RETRY_DELAY_S,
    sleep_fn=time.sleep,
):
    if not isinstance(event, dict):
        raise ValueError("Invalid event payload")
    if event.get("ref") != "refs/heads/master":
        return []

    candidates = [
        pr
        for pr in api.open_pulls()
        if is_master_target_pr(pr, api.repository)
        and not pr.get("draft")
        and "needs-human" in extract_labels(pr)
    ]
    if not candidates:
        return []

    results = []
    for candidate in candidates:
        number = parse_positive_int(candidate.get("number"), "pull_request.number")
        live_pr = fetch_mergeable_pr(
            api,
            number,
            max_attempts=max_attempts,
            retry_delay_s=retry_delay_s,
            sleep_fn=sleep_fn,
        )
        head_sha = _extract_dirty_needs_human_head(live_pr, api.repository)
        if head_sha is None:
            continue

        comments = api.comments(number)
        handoff = classify_current_handoff(comments, api.repository, head_sha)
        if handoff == "ci-approval":
            eligible = True
        elif handoff == "merge-ready":
            eligible = ci_ok_passed(api, head_sha)
        else:
            eligible = False
        if not eligible:
            continue

        # Revalidate live PR state and handoff immediately before mutating.
        revalidated_pr = api.pull(number)
        if _extract_dirty_needs_human_head(revalidated_pr, api.repository, expected_head_sha=head_sha) is None:
            continue
        revalidated_comments = api.comments(number)
        if classify_current_handoff(revalidated_comments, api.repository, head_sha) != handoff:
            continue

        revalidated_labels = extract_labels(revalidated_pr)
        revalidated_assignees = extract_assignees(revalidated_pr)
        taken = []
        api.remove_label(number, "needs-human")
        taken.append("remove:needs-human")
        if MAINTAINER in revalidated_assignees:
            api.remove_assignees(number, [MAINTAINER])
            taken.append(f"unassign:{MAINTAINER}")
        if "changes-requested" not in revalidated_labels:
            api.add_labels(number, ["changes-requested"])
            taken.append("add:changes-requested")
        if not has_conflict_notice(revalidated_comments, api.repository, head_sha):
            api.create_comment(number, conflict_notice_body(head_sha))
            taken.append("comment:conflict-notice")
        results.append((number, taken))
    return results


def handle_pr_synchronize(api, event):
    if not isinstance(event, dict):
        raise ValueError("Invalid event payload")
    if event.get("action") != "synchronize":
        return []
    pr = event.get("pull_request")
    if not isinstance(pr, dict):
        return []
    number = parse_positive_int(pr.get("number"), "pull_request.number")
    if "needs-human" not in extract_labels(pr):
        return []

    event_head_sha = _extract_synchronize_head_sha(event, pr)
    if event_head_sha is None:
        return []
    event_updated_at = parse_iso_timestamp(pr.get("updated_at"))

    live_pr = api.pull(number)
    if not _matches_live_synchronize_pr(live_pr, api.repository, event_head_sha):
        return []

    comments = api.comments(number)
    if has_fresh_current_head_handoff(comments, api.repository, event_head_sha, event_updated_at):
        return []

    # Revalidate live PR state and comments immediately before mutating.
    revalidated_pr = api.pull(number)
    if not _matches_live_synchronize_pr(revalidated_pr, api.repository, event_head_sha):
        return []
    revalidated_comments = api.comments(number)
    if has_fresh_current_head_handoff(
        revalidated_comments, api.repository, event_head_sha, event_updated_at
    ):
        return []

    taken = []
    api.remove_label(number, "needs-human")
    taken.append("remove:needs-human")
    if MAINTAINER in extract_assignees(revalidated_pr):
        api.remove_assignees(number, [MAINTAINER])
        taken.append(f"unassign:{MAINTAINER}")
    return [(number, taken)]


def handle_event(
    api,
    event_name,
    event,
    *,
    max_attempts=DEFAULT_MAX_MERGEABLE_ATTEMPTS,
    retry_delay_s=DEFAULT_RETRY_DELAY_S,
    sleep_fn=time.sleep,
):
    if event_name == "push":
        return handle_master_push(
            api,
            event,
            max_attempts=max_attempts,
            retry_delay_s=retry_delay_s,
            sleep_fn=sleep_fn,
        )
    if event_name == "pull_request_target":
        return handle_pr_synchronize(api, event)
    raise ValueError(f"Unsupported event: {event_name}")


def main():
    event_name = os.environ["GITHUB_EVENT_NAME"]
    event = json.loads(Path(os.environ["GITHUB_EVENT_PATH"]).read_text())
    api = GitHub(os.environ["GITHUB_REPOSITORY"], os.environ["GITHUB_TOKEN"])
    results = handle_event(api, event_name, event)
    if not results:
        print("No stale needs-human labels to clear.")
    else:
        for number, actions in results:
            print(f"PR #{number}: {', '.join(actions)}")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except Exception as error:
        print(f"needs-human-hygiene failed: {type(error).__name__}: {error}", file=sys.stderr)
        sys.exit(1)
