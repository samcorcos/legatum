#!/usr/bin/env python3
"""Decide whether a pull request needs the `map-3d` jobs in ci.yml: "run", or "skip" when every file it changes is
on HARMLESS, so nothing the website or its 3D tests are built from has changed. Any doubt or error means "run".
scripts/test_map_3d_decision.py fails if a build or test file starts to read a listed path.
"""
import os
import re
import subprocess
import sys

# (paths, why no change there can reach the built site or the 3D map tests). Each entry names its file types, so a file
# that changes how others are read (package.json, tsconfig.json, .gitattributes, Cargo.toml) is never harmless.
HARMLESS = [
    (r"(docs|plans|\.claude)/.+\.md", "notes and agent instructions"),
    (r"plans/[^/]+\.txt", "progress notes"),
    (r"[^/]+\.md", "notes at the top of the repository"),
    (r"tools/art/.+\.py", "makes art by hand; the site uses only the finished files, which are kept elsewhere"),
    (r"tools/(sim|ops|gates)/[^/]+\.py", "simulation scripts, and checks on machines and pull requests"),
    (r"scripts/test_[^/]+\.py", "tests of scripts"),
    (r"crates/(sim|analysis|rl|archive)/(src|tests|examples)/.+\.rs", "crates that neither WASM package depends on"),
    (r"crates/[^/]+/(tests|examples)/.+\.rs", "Rust tests and examples, which are not part of a WASM package"),
    (r"app/src/.+\.test\.tsx?", "unit tests, which the site does not import"),
    (r"app/e2e/(?!saves/)(?!(autosave|chromiumGpu|fixtures|lateRaceSave|listedName|mapSeed|startOnline|turnActions)\.).+\.ts",
     "other browser tests; the named helpers are left out, because the 3D tests use them"),
    (r"app/src/test/(?!fixtures/)(?!(assaultFixture|coreFixture|currentSave|fixtureEngine|fixtureState|lastBridgeFixture|"
     r"onlineGuest|surfaceAudit|vpHoldFixture|wallsFixture)\.).+\.tsx?",
     "helpers of unit tests; the named helpers are left out, because the 3D tests use them"),
]
LISTED = re.compile("|".join(f"(?:{paths})" for paths, _ in HARMLESS))
FILE_MODES = {"000000", "100644", "100755"}  # Absent, plain or executable: not a symlink or a submodule.


def harmless(path):
    return LISTED.fullmatch(path) is not None and "node_modules" not in path.split("/")


def git(*args):
    return subprocess.run(["git", *args], check=True, capture_output=True).stdout.decode()


def decide(event):
    """Return ("run" or "skip", the reason in plain words)."""
    if event != "pull_request":
        return "run", "only a pull request may skip them."
    try:
        # GitHub tests a pull request as a merge whose first parent is the base.
        if len(git("rev-parse", "HEAD^@").split()) != 2:
            return "run", "this is not a merge of a pull request into its base."
        fields = git("diff", "--raw", "-z", "--no-renames", "--no-abbrev", "HEAD^1", "HEAD").split("\0")
        if fields.pop() != "" or not fields or len(fields) % 2:
            return "run", "the list of changed files is empty or incomplete."
        for info, path in zip(fields[::2], fields[1::2]):
            before, after, _, _, status = info.removeprefix(":").split(" ")
            if status not in ("A", "M") or not {before, after} <= FILE_MODES:
                return "run", f"`{path}` was deleted, or is not an ordinary file."
            if not harmless(path):
                return "run", f"`{path}` may change the website or its 3D tests."
    except Exception as error:  # Whatever went wrong, the checks run.
        return "run", f"the changed files could not be read ({type(error).__name__})."
    return "skip", "nothing the website or its 3D tests are built from has changed."


def main():
    decision, reason = decide(os.environ.get("GITHUB_EVENT_NAME"))
    line = f"3D map tests (`map-3d`): **{'skipped' if decision == 'skip' else 'needed'}**, because {reason}"
    print(line)
    for name, text in (("GITHUB_OUTPUT", f"decision={decision}"), ("GITHUB_STEP_SUMMARY", line)):
        if name in os.environ:
            with open(os.environ[name], "a", encoding="utf-8") as out:
                out.write(text + "\n")


if __name__ == "__main__":
    sys.exit(main())
