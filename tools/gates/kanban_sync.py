#!/usr/bin/env python3
"""Sync Legatum issues and pull requests to GitHub Project #2 Kanban columns.

Runs from trusted default-branch code only. Reads item metadata strictly from
GITHUB_EVENT_PATH (never checking out or executing untrusted PR code) and uses
PROJECT_TOKEN for GitHub Projects v2 GraphQL mutations.
"""

from __future__ import annotations

import json
import os
import sys
import urllib.error
import urllib.request
from typing import Any, Iterable

GRAPHQL_URL = "https://api.github.com/graphql"
PROJECT_ID = "PVT_kwHOACgSt84BuvMX"
STATUS_FIELD_ID = "PVTSSF_lAHOACgSt84BuvMXzhsyNjQ"
SKIP_LABELS = frozenset({"budget-board"})

# Canonical Kanban columns from docs/ops/multi-agent.md.
COLUMNS: tuple[tuple[str, str, str], ...] = (
    ("Triage", "GRAY", "Unlabeled issues awaiting triage"),
    ("Design Review", "PINK", "Pre-implementation RFC / design review"),
    ("Ready", "BLUE", "Scoped and ready for an agent to claim"),
    ("In Progress", "YELLOW", "Actively claimed, draft PR, or handoff"),
    ("Peer Review", "ORANGE", "Ready PR under peer review or revisions"),
    ("Needs Human", "RED", "Blocked on maintainer decision or merge"),
    ("Done", "PURPLE", "Closed issue or merged PR"),
)


def classify_column(
    state: str,
    labels: Iterable[str],
    *,
    is_pr: bool = False,
    is_draft: bool = False,
) -> str | None:
    """Map an issue or pull request's state and labels to a Kanban Status column.

    Returns None when the item should be excluded from the board (e.g. budget-board).
    """
    norm = {label.strip().lower() for label in labels if label and label.strip()}
    if norm & SKIP_LABELS:
        return None

    if state.strip().upper() in {"CLOSED", "MERGED"}:
        return "Done"

    if "needs-human" in norm or "needs-info" in norm:
        return "Needs Human"

    if (
        "needs-review" in norm
        or "changes-requested" in norm
        or any(label.startswith("reviewing:") for label in norm)
    ):
        return "Peer Review"

    if "needs-design-review" in norm or any(
        label.startswith("design-review:") for label in norm
    ):
        return "Design Review"

    if (
        "status:handoff" in norm
        or any(label.startswith("claimed:") for label in norm)
        or (is_pr and is_draft)
    ):
        return "In Progress"

    if "agent:ready" in norm:
        return "Ready"

    if is_pr:
        return "In Progress"

    return "Triage"


def graphql(token: str, query: str, variables: dict[str, Any] | None = None) -> dict[str, Any]:
    """Execute a GitHub GraphQL request and return the `data` payload."""
    payload = json.dumps({"query": query, "variables": variables or {}}).encode("utf-8")
    req = urllib.request.Request(
        GRAPHQL_URL,
        data=payload,
        headers={
            "Authorization": f"Bearer {token}",
            "Content-Type": "application/json",
            "Accept": "application/vnd.github+json",
            "User-Agent": "legatum-kanban-sync",
        },
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=30) as resp:
            body = json.loads(resp.read().decode("utf-8"))
    except urllib.error.HTTPError as exc:
        detail = exc.read().decode("utf-8", errors="replace")
        raise RuntimeError(f"GitHub GraphQL HTTP {exc.code}: {detail}") from exc

    if body.get("errors"):
        raise RuntimeError(f"GitHub GraphQL errors: {json.dumps(body['errors'])}")
    return body["data"]


def fetch_status_options(token: str, project_id: str) -> dict[str, str]:
    """Return a {option_name: option_id} mapping for the project's Status field."""
    data = graphql(
        token,
        """
        query($projectId: ID!) {
          node(id: $projectId) {
            ... on ProjectV2 {
              field(name: "Status") {
                ... on ProjectV2SingleSelectField {
                  id
                  options { id name }
                }
              }
            }
          }
        }
        """,
        {"projectId": project_id},
    )
    field = (data.get("node") or {}).get("field") or {}
    return {opt["name"]: opt["id"] for opt in field.get("options") or []}


def ensure_status_options(
    token: str,
    project_id: str = PROJECT_ID,
    field_id: str = STATUS_FIELD_ID,
) -> dict[str, str]:
    """Ensure all 7 canonical Kanban columns exist on the Status field."""
    existing = fetch_status_options(token, project_id)
    expected_names = [name for name, _, _ in COLUMNS]
    if all(name in existing for name in expected_names):
        return existing

    options_input = []
    for name, color, description in COLUMNS:
        entry: dict[str, str] = {
            "name": name,
            "color": color,
            "description": description,
        }
        if name in existing:
            entry["id"] = existing[name]
        options_input.append(entry)

    data = graphql(
        token,
        """
        mutation($fieldId: ID!, $options: [ProjectV2SingleSelectFieldOptionInput!]!) {
          updateProjectV2Field(input: {
            fieldId: $fieldId,
            singleSelectOptions: $options
          }) {
            projectV2Field {
              ... on ProjectV2SingleSelectField {
                options { id name }
              }
            }
          }
        }
        """,
        {"fieldId": field_id, "options": options_input},
    )
    updated = (
        data.get("updateProjectV2Field", {})
        .get("projectV2Field", {})
        .get("options", [])
    )
    return {opt["name"]: opt["id"] for opt in updated}


def sync_item(
    token: str,
    content_node_id: str,
    column: str,
    option_ids: dict[str, str],
    *,
    project_id: str = PROJECT_ID,
    field_id: str = STATUS_FIELD_ID,
) -> str:
    """Add an issue/PR to the project (idempotent) and set its Status column."""
    option_id = option_ids[column]
    add_data = graphql(
        token,
        """
        mutation($projectId: ID!, $contentId: ID!) {
          addProjectV2ItemById(input: {projectId: $projectId, contentId: $contentId}) {
            item { id }
          }
        }
        """,
        {"projectId": project_id, "contentId": content_node_id},
    )
    item_id = add_data["addProjectV2ItemById"]["item"]["id"]

    graphql(
        token,
        """
        mutation($projectId: ID!, $itemId: ID!, $fieldId: ID!, $optionId: String!) {
          updateProjectV2ItemFieldValue(input: {
            projectId: $projectId,
            itemId: $itemId,
            fieldId: $fieldId,
            value: { singleSelectOptionId: $optionId }
          }) {
            projectV2Item { id }
          }
        }
        """,
        {
            "projectId": project_id,
            "itemId": item_id,
            "fieldId": field_id,
            "optionId": option_id,
        },
    )
    return item_id


def iter_open_repo_items(
    token: str, owner: str, repo: str
) -> list[dict[str, Any]]:
    """Fetch all currently open issues and pull requests in the repository."""
    items: list[dict[str, Any]] = []

    for kind in ("issues", "pullRequests"):
        cursor: str | None = None
        is_pr = kind == "pullRequests"
        draft_field = "isDraft" if is_pr else ""
        query = f"""
        query($owner: String!, $repo: String!, $cursor: String) {{
          repository(owner: $owner, name: $repo) {{
            {kind}(states: OPEN, first: 100, after: $cursor) {{
              pageInfo {{ hasNextPage endCursor }}
              nodes {{
                id
                number
                state
                {draft_field}
                labels(first: 50) {{ nodes {{ name }} }}
              }}
            }}
          }}
        }}
        """
        while True:
            data = graphql(
                token,
                query,
                {"owner": owner, "repo": repo, "cursor": cursor},
            )
            conn = data["repository"][kind]
            for node in conn["nodes"]:
                items.append(
                    {
                        "node_id": node["id"],
                        "number": node["number"],
                        "state": node["state"],
                        "is_pr": is_pr,
                        "is_draft": bool(node.get("isDraft", False)),
                        "labels": [
                            lbl["name"]
                            for lbl in (node.get("labels") or {}).get("nodes") or []
                        ],
                    }
                )
            if not conn["pageInfo"]["hasNextPage"]:
                break
            cursor = conn["pageInfo"]["endCursor"]

    return items


def extract_event_item(
    event_name: str, payload: dict[str, Any]
) -> dict[str, Any] | None:
    """Extract normalized item fields from a GitHub Actions event payload."""
    if event_name == "issues":
        issue = payload.get("issue") or {}
        if not issue or "pull_request" in issue:
            return None
        return {
            "node_id": issue["node_id"],
            "number": issue.get("number"),
            "state": issue.get("state", "open"),
            "is_pr": False,
            "is_draft": False,
            "labels": [lbl["name"] for lbl in issue.get("labels") or []],
        }

    if event_name == "pull_request_target":
        pr = payload.get("pull_request") or {}
        if not pr:
            return None
        state = "MERGED" if pr.get("merged") else pr.get("state", "open")
        return {
            "node_id": pr["node_id"],
            "number": pr.get("number"),
            "state": state,
            "is_pr": True,
            "is_draft": bool(pr.get("draft", False)),
            "labels": [lbl["name"] for lbl in pr.get("labels") or []],
        }

    return None


def main() -> int:
    token = os.environ.get("PROJECT_TOKEN", "").strip()
    if not token:
        print("Error: PROJECT_TOKEN secret is not set.", file=sys.stderr)
        return 1

    event_name = os.environ.get("GITHUB_EVENT_NAME", "").strip()
    option_ids = ensure_status_options(token)

    if event_name == "workflow_dispatch":
        backfill = os.environ.get("INPUT_BACKFILL", "true").strip().lower() == "true"
        print(f"Verified Kanban columns: {', '.join(name for name, _, _ in COLUMNS)}")
        if not backfill:
            return 0

        repo_slug = os.environ.get("GITHUB_REPOSITORY", "samcorcos/legatum")
        owner, repo = repo_slug.split("/", 1)
        items = iter_open_repo_items(token, owner, repo)
        synced = 0
        skipped = 0
        for item in items:
            col = classify_column(
                item["state"],
                item["labels"],
                is_pr=item["is_pr"],
                is_draft=item["is_draft"],
            )
            if col is None:
                skipped += 1
                continue
            sync_item(token, item["node_id"], col, option_ids)
            synced += 1
            kind = "PR" if item["is_pr"] else "Issue"
            print(f"Synced {kind} #{item['number']} -> {col}")
        print(f"Backfill complete: {synced} synced, {skipped} skipped.")
        return 0

    event_path = os.environ.get("GITHUB_EVENT_PATH", "")
    if not event_path or not os.path.isfile(event_path):
        print(f"No event payload for event={event_name!r}; nothing to do.")
        return 0

    with open(event_path, "r", encoding="utf-8") as fh:
        payload = json.load(fh)

    item = extract_event_item(event_name, payload)
    if item is None:
        print(f"Skipping unsupported or non-item event={event_name!r}.")
        return 0

    col = classify_column(
        item["state"],
        item["labels"],
        is_pr=item["is_pr"],
        is_draft=item["is_draft"],
    )
    if col is None:
        print(f"Skipping #{item['number']} (excluded label).")
        return 0

    sync_item(token, item["node_id"], col, option_ids)
    kind = "PR" if item["is_pr"] else "Issue"
    print(f"Synced {kind} #{item['number']} -> {col}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
