#!/usr/bin/env python3
"""Commit identity check: a GitHub noreply address on a commit must carry its account's real number.

GitHub credits `<number>+<login>@users.noreply.github.com` by the number alone. A mistyped number (for example two
digits swapped) credits whichever unrelated account owns that number, and the commit then shows a stranger as its
author. This check reads the author, committer and Co-authored-by trailers of every commit in BASE..TIP and fails
when a noreply address names a known login with the wrong number. Unknown logins are left alone.

  tools/gates/commit_identity.py [--repo DIR] BASE TIP
Exit 1 when anything is found.
"""
import argparse
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from common import git  # noqa: E402

# GitHub account numbers of the people whose noreply address agents write by hand (public: shown by the GitHub API).
KNOWN = {"samcorcos": 2626231}
NOREPLY = re.compile(r"\b(\d+)\+([A-Za-z0-9-]+)@users\.noreply\.github\.com\b", re.I)
SEP, END = "\x1f", "\x1e"


def check(repo, base, tip):
    fmt = SEP.join(["%H", "%an <%ae>", "%cn <%ce>", "%(trailers:key=Co-authored-by,valueonly,separator=%x1d)"]) + END
    out = git(repo, "log", f"--format={fmt}", f"{base}..{tip}") or ""
    findings = []
    for rec in out.split(END):
        parts = rec.strip("\n").split(SEP)
        if len(parts) < 4:
            continue
        sha, people = parts[0], [("author", parts[1]), ("committer", parts[2])]
        people += [("Co-authored-by", p.strip()) for p in parts[3].split("\x1d") if p.strip()]
        for role, who in people:
            for m in NOREPLY.finditer(who):
                number, login = int(m.group(1)), m.group(2).lower()
                want = KNOWN.get(login)
                if want is not None and number != want:
                    findings.append(f"{sha[:9]}: {role} has a GitHub noreply address whose account number does "
                                    "not match its login, so GitHub credits an unrelated account. Copy the "
                                    "configured noreply address exactly and fix the commit before merging")
    return findings


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--repo", default=".")
    ap.add_argument("base")
    ap.add_argument("tip")
    a = ap.parse_args(argv)
    findings = check(a.repo, a.base, a.tip)
    for f in findings:
        print(f)
    return 1 if findings else 0


if __name__ == "__main__":
    sys.exit(main())
