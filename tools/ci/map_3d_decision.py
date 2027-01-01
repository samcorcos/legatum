#!/usr/bin/env python3
"""Decide whether a pull request needs the slow `map-3d` and `rust-test` jobs in ci.yml: "run" or "skip" for each.

`map-3d` is skipped when every changed file is on HARMLESS (nothing the website or its 3D tests are built from) or on
UNLIKELY (not what the 3D map draws or what its tests check). `rust-test` is skipped when every changed file is on
NOT_RUST. Any other path, doubt or error means "run". A push to master that changes code runs `rust-test` and leaves
`map-3d` to ci.yml's scheduled run on master, which runs both if code changed since the last one that passed.
scripts/test_map_3d_decision.py checks the lists against the files that are really read.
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
    (r"app/e2e/(?!saves/)(?!(autosave|chromiumGpu|fixtures|lateRaceSave|limitedWarSave|listedName|mapSeed|startOnline|turnActions)\.).+\.ts",
     "other browser tests; the named helpers are left out, because the 3D tests use them"),
    (r"app/src/test/(?!fixtures/)(?!(assaultFixture|coreFixture|currentSave|fixtureEngine|fixtureState|lastBridgeFixture|"
     r"onlineGuest|surfaceAudit|vpHoldFixture|wallsFixture)\.).+\.tsx?",
     "helpers of unit tests; the named helpers are left out, because the 3D tests use them"),
]
# (paths, why a change there is unlikely to change what the 3D map draws or what its tests check). The computer players do
# reach the website, and the 3D tests play against them, so such a change can still fail a test. The scheduled run on
# master tests it again. The rest of this list never reaches the website, apart from the rules version.
UNLIKELY = [
    (r"crates/ai/src/(?!(lib|scripted)\.rs).+\.(rs|json|md|gz|zst)",
     "the computer players' choices, offers to other players included: the map draws whatever game they play, and no 3D test "
     "waits for an offer. The two named files are left out, because every choice goes through them"),
    (r"crates/(core|client)/src/(.+/)?(\w+_)?tests(/.+)?\.rs", "Rust unit tests, which are not part of a WASM package"),
    (r"crates/core/rules-changes/.+\.md", "one note for each change of rules; they only count up the rules version"),
    (r"crates/sim/tests/.+\.(json|md)", "expected results of the simulator's tests"),
    (r"scenarios/.+\.json", "positions for simulations"),
    (r"\.github/workflows/(?!ci\.yml).+\.yml", "other workflows; only ci.yml starts the 3D map tests"),
]
# (paths, why no Rust test can notice a change there).
NOT_RUST = [
    (r"(docs|plans|\.claude)/.+\.md|[^/]+\.md", "notes, which skip every test when they change alone"),
    (r"app/(src|e2e|e2e-hosted)/(?!map/mapSurface\.ts$).+\.(ts|tsx|css)",
     "the app's own code; Rust tests read only its JSON files, saves and pictures, and one number in mapSurface.ts"),
]
FILE_MODES = {"000000", "100644", "100755"}  # Absent, plain or executable: not a symlink or a submodule.


def listed(path, *lists):
    return "node_modules" not in path.split("/") and any(re.fullmatch("|".join(f"(?:{paths})" for paths, _ in rows), path) for rows in lists)


def harmless(path):
    return listed(path, HARMLESS)


def unlikely(path):
    return listed(path, UNLIKELY)


# The output each job's `if:` reads, the job, the lists of paths it may be skipped for, and whether a push to master leaves
# it to the scheduled run.
JOBS = (("decision", "map-3d", (HARMLESS, UNLIKELY), True), ("rust-tests", "rust-test", (NOT_RUST,), False))


def git(*args):
    return subprocess.run(["git", *args], check=True, capture_output=True).stdout.decode()


def decide(event, lists=(HARMLESS, UNLIKELY), scheduled=True):
    """Return ("run" or "skip", the reason in plain words) for a job that may be skipped for these lists of paths."""
    if event == "push" and scheduled:
        return "skip", "a push to master leaves it to the scheduled run, every two hours."
    if event != "pull_request":
        return "run", "only a pull request may skip it for the files it changes."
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
            if not listed(path, *lists):
                return "run", f"`{path}` may change what it checks."
    except Exception as error:  # Whatever went wrong, the checks run.
        return "run", f"the changed files could not be read ({type(error).__name__})."
    return "skip", "no changed file is likely to affect it. It still runs on master."


def main():
    for output, job, lists, scheduled in JOBS:
        decision, reason = decide(os.environ.get("GITHUB_EVENT_NAME"), lists, scheduled)
        line = f"`{job}`: **{'skipped' if decision == 'skip' else 'needed'}**, because {reason}"
        print(line)
        for name, text in (("GITHUB_OUTPUT", f"{output}={decision}"), ("GITHUB_STEP_SUMMARY", line + "\n")):
            if name in os.environ:
                with open(os.environ[name], "a", encoding="utf-8") as out:
                    out.write(text + "\n")


if __name__ == "__main__":
    sys.exit(main())
