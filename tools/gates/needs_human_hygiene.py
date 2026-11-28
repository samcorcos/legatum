#!/usr/bin/env python3
"""Auto-clear stale `needs-human` labels on master pushes and PR updates.

Runs only trusted default-branch code. Never checks out or executes PR head code;
treats all PR metadata and comments as untrusted data.

Fail-closed state transitions:
- `push` to `refs/heads/master`:
  Inspect open, non-draft PRs targeting `master` that currently have `needs-human`.
  Fetch individual PR mergeability (retrying briefly while GitHub computes
  `mergeable == null` / `mergeable_state == "unknown"`). If the live PR is
  `mergeable is False` and `mergeable_state == "dirty"`, AND the PR is merge/CI-ready
  (either `ci-ok` is `success` on the current `head.sha`, or the latest trusted
  comment carries an active `Legatum ci-approval: <head_sha>` marker):
  - remove `needs-human` (and unassign `samcorcos` if assigned),
  - add `changes-requested` (if not already present),
  - post a concise, deduplicated conflict notice (`Legatum conflict-notice: <head_sha>`).
  Design/product holds where `ci-ok` has not passed and no active `ci-approval`
  marker exists are left untouched in `needs-human`.
- `pull_request_target` (`synchronize`):
  If the PR currently has `needs-human`, re-read live PR state and remove
  `needs-human` (and unassign `samcorcos` if assigned) so stale human-review or
  CI-approval handoffs do not linger on the new head commit.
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
REPO = re.compile(r"[A-Za-z0-9][A-Za-z0-9_.-]*/[A-Za-z0-9][A-Za-z0-9_.-]*\Z")
POS_INT = re.compile(r"[1-9][0-9]{0,18}\Z")
CI_APPROVAL = re.compile(r"Legatum ci-approval: ([0-9a-f]{40})(?: run=([1-9][0-9]{0,18}))?\Z")
CONFLICT_NOTICE = re.compile(r"Legatum conflict-notice: ([0-9a-f]{40})\Z")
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


def comment_order(comment):
    raw_ts = comment.get("updated_at") or comment.get("created_at")
    if isinstance(raw_ts, str) and raw_ts:
        stamp = datetime.fromisoformat(raw_ts.replace("Z", "+00:00"))
    else:
        stamp = datetime.min.replace(tzinfo=timezone.utc)
    return stamp, parse_positive_int(comment.get("id"), "comment.id")


def has_active_ci_approval_handoff(comments, repository, head_sha):
    trusted = [c for c in comments if is_trusted_comment(c, repository)]
    if not trusted:
        return False
    latest = max(trusted, key=comment_order)
    marker = parse_ci_approval_marker(latest.get("body"))
    if marker is None:
        return False
    marker_sha, _ = marker
    return marker_sha == head_sha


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
        if not is_master_target_pr(live_pr, api.repository) or live_pr.get("draft"):
            continue
        live_labels = extract_labels(live_pr)
        if "needs-human" not in live_labels:
            continue
        if live_pr.get("mergeable") is not False or live_pr.get("mergeable_state") != "dirty":
            continue

        head_sha = (live_pr.get("head") or {}).get("sha")
        if not isinstance(head_sha, str) or not SHA.fullmatch(head_sha):
            continue

        comments = api.comments(number)
        eligible = ci_ok_passed(api, head_sha) or has_active_ci_approval_handoff(
            comments, api.repository, head_sha
        )
        if not eligible:
            continue

        live_assignees = extract_assignees(live_pr)
        taken = []
        api.remove_label(number, "needs-human")
        taken.append("remove:needs-human")
        if MAINTAINER in live_assignees:
            api.remove_assignees(number, [MAINTAINER])
            taken.append(f"unassign:{MAINTAINER}")
        if "changes-requested" not in live_labels:
            api.add_labels(number, ["changes-requested"])
            taken.append("add:changes-requested")
        if not has_conflict_notice(comments, api.repository, head_sha):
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

    live_pr = api.pull(number)
    if live_pr.get("state") != "open":
        return []
    if ((live_pr.get("base") or {}).get("repo") or {}).get("full_name") != api.repository:
        return []
    live_labels = extract_labels(live_pr)
    if "needs-human" not in live_labels:
        return []

    taken = []
    api.remove_label(number, "needs-human")
    taken.append("remove:needs-human")
    if MAINTAINER in extract_assignees(live_pr):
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
