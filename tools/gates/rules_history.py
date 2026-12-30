"""Read the same add-only rules history from any Git tree, including shallow checkouts."""
import re
from common import git, show

ROOT = "crates/core/rules-changes/"
ENTRY = re.compile(r"[a-z0-9]+(?:-[a-z0-9]+)*\.md")


def history(repo, rev):
    rows = git(repo, "ls-tree", "-z", rev, "--", ROOT)
    if rows is None:
        raise ValueError(f"cannot read rules history on {rev}")
    entries = {}
    for row in rows.split("\0")[:-1]:
        info, path = row.split("\t", 1)
        name = path.removeprefix(ROOT)
        if not info.startswith("100644 blob ") or (name != "BASE" and not ENTRY.fullmatch(name)):
            raise ValueError(f"invalid rules history entry {path}")
        entries[name] = info
    if not entries:
        source = show(repo, rev, "crates/core/src/lib.rs") or ""
        old = re.search(r"pub const RULES_VERSION:\s*u32\s*=\s*(\d+)\s*;", source)
        return (int(old[1]) if old else None), {}
    base = show(repo, rev, ROOT + "BASE") or ""
    if not re.fullmatch(r"[1-9][0-9]*\n?", base):
        raise ValueError("missing or invalid rules history BASE")
    return int(base) + len(entries) - 1, entries


def check_history(repo, base, tip):
    old, before = history(repo, base)
    new, after = history(repo, tip)
    for name, blob in before.items():
        if after.get(name) != blob:
            raise ValueError(f"{ROOT}{name} must not be changed, renamed or deleted")
    if not before and after and new != old:
        raise ValueError("the transition to counted history must preserve the rules version")
    return old, new
