#!/usr/bin/env python3
"""Why is the full browser run red? Read-only: asks GitHub (through `gh`) for the runs on master and this checkout for the merges.

  python3 tools/ci/why_red.py            the newest finished run
  python3 tools/ci/why_red.py --run ID   an older one, judged only by what came before it

Each failing test, at each window size, is one of:
  new          it passed in the full run before this one
  already red  it also failed in the run before; the run it first failed in is named
  random       it passed on a commit where it now fails
  unknown      no earlier run that was read shows it passing
A test that once recovered with its own file unchanged, or did both on an older commit, is marked "may be random". The game
may also have been repaired and broken again, so it keeps its suspects.

The merges since a test last passed are ranked by the rare words their app code shares with the test. Tried on 48 past
breakages, the right merge was among the first three in 23 with a day between runs, and would have been in 33 with four
hours between them (docs/learnings/2027-01/01-rules-tried-to-pick-the-nightly-tests.md). So a
suspect is where to look first, not a verdict. Where no merge shares a word with the test, it takes the suspects of a test in
the same file that broke in the same gap, or else the three newest merges, and says so. Fetch origin first.
"""
import argparse, collections, concurrent.futures as cf, json, math, re, subprocess, sys

REPO, WORKFLOW = "samcorcos/legatum", "e2e-nightly.yml"
RUNS = 25  # Finished runs to read: enough to see a test that fails now and then.
ANSI = re.compile(r"\x1b\[[0-9;]*m")
FAILED = re.compile(r"^\s+\[[\w-]+\] › (e2e/\S+?\.ts):\d+:\d+ › (.+?)[\s─]*$")  # Some names end in the dashes of a heading.
WORD = re.compile(r"[A-Za-z0-9’'+−-]+[:.,]?")
ID = re.compile(r"[a-zA-Z][a-zA-Z0-9]*(?:-[a-zA-Z0-9]+)+|\b[a-z]+[A-Z][A-Za-z]+\b")
LITERAL = re.compile(r"'(?:[^'\\\n]|\\.)*'|\"(?:[^\"\\\n]|\\.)*\"|`(?:[^`\\]|\\.)*`|(?<=[(,=:\s])/(?![/*])(?:[^/\\\n]|\\.)+/")
TEST = re.compile(r"(?<![\w.])test(?:\.(?:only|fixme|slow))?\(\s*(['\"`])((?:\\.|(?!\1).)*)\1", re.S)
SIZE = re.compile(r"\b\d{3,4}\s?[x×]\s?\d{3,4}\b")


def run(*args, ok=(0,)):
    r = subprocess.run(args, capture_output=True, text=True, errors="replace", timeout=120)
    if r.returncode not in ok:
        raise RuntimeError(f"{' '.join(args[:4])}: {r.stderr.strip()[:300]}")
    return r.stdout


def git(*args, ok=(0,)):
    return run("git", *args, ok=ok)


def failures(log):
    """The tests each failed job lists, as {job: {(spec, title)}}. A job that died before its list has none."""
    out, listing = collections.defaultdict(set), {}
    for line in log.splitlines():
        job, _, rest = line.partition("\t")
        text = ANSI.sub("", rest.partition("\t")[2])[29:]  # After the step name: a timestamp and a space.
        out[job]
        if re.match(r"\s+\d+ failed\s*$", text):
            listing[job] = True
        elif listing.get(job) and (m := FAILED.match(text)):
            out[job].add((m[1], m[2]))
        else:
            listing[job] = False
    return dict(out)


def read_run(r):
    """{'sha', 'failed', 'whole'}: `whole` is false when a job failed without naming a test, so silence proves nothing."""
    out = {**r, "failed": set(), "whole": True}
    if r["conclusion"] == "success":
        return out
    jobs = json.loads(run("gh", "api", f"repos/{REPO}/actions/runs/{r['id']}/jobs?per_page=100"))["jobs"]
    try:
        named = failures(run("gh", "run", "view", str(r["id"]), "-R", REPO, "--log-failed"))
    except (RuntimeError, subprocess.TimeoutExpired):  # GitHub keeps logs for a limited time.
        named = {}
    for tests in named.values():
        out["failed"] |= tests
    out["whole"] = all(j["conclusion"] == "success" or named.get(j["name"]) for j in jobs)
    return out


def history(limit, upto=None):
    """Finished runs on master, newest first."""
    runs = json.loads(run("gh", "api", f"repos/{REPO}/actions/workflows/{WORKFLOW}/runs?branch=master&status=completed&per_page=100"))["workflow_runs"]
    runs = [{"id": r["id"], "sha": r["head_sha"], "conclusion": r["conclusion"], "at": r["created_at"], "event": r["event"]} for r in runs
            if r["conclusion"] in ("success", "failure", "timed_out")]
    if upto:
        if not any(r["id"] == upto for r in runs):
            raise SystemExit(f"Run {upto} is not among the last finished runs on master.")
        runs = [r for r in runs if r["id"] <= upto]
    with cf.ThreadPoolExecutor(8) as pool:
        return list(pool.map(read_run, runs[:limit]))


def standing(test, runs, same_file):
    """(kind, may be random, the run it first failed in, the last run it passed in or None). `runs`: newest first, failing in the first."""
    # A run whose job died says nothing about a test it does not name.
    known = [(r, test in r["failed"]) for r in runs if r["whole"] or test in r["failed"]]
    streak = next((i for i, (_, failed) in enumerate(known) if not failed), len(known))
    first, passed = known[streak - 1][0], known[streak][0] if streak < len(known) else None
    both = {r["sha"] for r, failed in known if failed} & {r["sha"] for r, failed in known if not failed}
    if both & {r["sha"] for r, _ in known[:streak]}:
        kind = "random"
    else:
        kind = "unknown" if not passed else "new" if streak == 1 else "already red"
    recovered = bool(both) or any(was and not failed and same_file(test[0], older["sha"], newer["sha"])
                    for (newer, failed), (older, was) in zip(known[streak:], known[streak + 1:]))
    return kind, recovered and kind != "random", first, passed


def grams(text):
    """What a player would read, and names of things: pairs of words, long capitalised words, compound names."""
    text = re.sub(r"\\(.)", r"\1", re.sub(r"\$?\{[^{}]*\}", " | ", text))
    out = {m for m in ID.findall(text) if len(m) > 5}
    for piece in re.split(r"[|<>{}()\[\]=\"`;]|\s{2,}", text):
        words = WORD.findall(piece)
        out |= {w for w in words if len(w) > 6 and w[0].isupper()}
        out |= {p for p in map(" ".join, zip(words, words[1:])) if len(p) >= 7 and re.search(r"[a-z]{3}", p)}
    return out


def test_words(source, title):
    """The grams of the text in the test named at the end of `title` (the whole file if it can't be found)."""
    starts = list(TEST.finditer(source))
    for i, m in enumerate(starts):
        name = ".+?".join(re.escape(part) for part in re.split(r"\$\{[^}]*\}", re.sub(r"\\(.)", r"\1", m[2])))
        if re.search(f"(?:^|› ){name}$", title, re.S):
            source = source[m.start():starts[i + 1].start() if i + 1 < len(starts) else len(source)]
            break
    return set().union(*(grams(x[1:-1]) for x in LITERAL.findall(source)), set())


def app_words(sha):
    """The grams of the app code a merge changed, without tests, comments and imports."""
    out, skip = set(), False
    for line in git("show", "--first-parent", "-m", "--format=", "-U0", "--no-renames", sha, "--", "app/src").splitlines():
        if line.startswith("diff --git"):
            skip = not re.search(r"\.(tsx?|css)$", line) or bool(re.search(r"\.test\.|/test/", line))
        elif not skip and line[:1] in "+-" and line[:3] not in ("+++", "---") and not re.match(r"(//|/?\*|import\b)", line[1:].strip()):
            out |= grams(line[1:])
    return out


def rank(wanted, merges):
    """[(score, merge)], best first, without the merges that share nothing. `merges`: {sha: grams}."""
    seen = collections.Counter(g for words in merges.values() for g in words)
    scored = [(sum(math.log((len(merges) + 1) / seen[g]) for g in wanted & words) / math.sqrt(50 + len(words)), sha) for sha, words in merges.items()]
    return sorted([s for s in scored if s[0] > 0], key=lambda s: -s[0])


def subject(sha):
    return git("log", "-1", "--format=%h %s", sha).strip()


def main():
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("--run", type=int)
    runs = history(RUNS, args.parse_args().run)
    if not runs:
        raise SystemExit("No finished full browser run on master.")
    now = runs[0]
    planned = [r for r in runs if r["event"] == "schedule"][:20]
    print(f"Full browser run {now['id']} on {now['sha'][:10]}, {now['at']}: {now['conclusion']}")
    print(f"Scheduled runs: {sum(r['conclusion'] == 'success' for r in planned)} of the last {len(planned)} passed.")
    if not now["whole"]:
        print("A job failed without naming a test. Read its log: what follows may be incomplete.")
    if not now["failed"]:
        return
    same = lambda spec, a, b: not git("diff", "--name-only", a, b, "--", f"app/{spec}").strip()
    groups = collections.defaultdict(list)
    for test in sorted(now["failed"]):  # One fault usually fails a test at every window size, in the same runs.
        kind, recovered, first, passed = standing(test, runs, same)
        groups[kind, recovered, first["id"], passed and passed["id"], test[0], SIZE.sub("…", test[1])].append((test, first, passed))
    results = [(kind, recovered, *found[0][1:], [test for test, _, _ in found]) for (kind, recovered, *_), found in groups.items()]
    gaps = {(passed["sha"], first["sha"]) for kind, _, first, passed, _ in results if kind != "random" and passed}
    merges = {gap: git("rev-list", "--first-parent", "..".join(gap), "--", "app/src").split() for gap in gaps}
    with cf.ThreadPoolExecutor(8) as pool:
        todo = sorted({sha for found in merges.values() for sha in found})
        words = dict(zip(todo, pool.map(app_words, todo)))
    suspects, by_file = {}, {}
    for kind, _, first, passed, tests in results:
        if kind != "random" and passed:
            (spec, title), gap = tests[0], (passed["sha"], first["sha"])
            found = suspects[tests[0]] = rank(test_words(git("show", f"{first['sha']}:app/{spec}"), title), {s: words[s] for s in merges[gap]})[:3]
            if found and found[0][0] > by_file.get((spec, gap), [(0, "")])[0][0]:
                by_file[spec, gap] = found
    for kind in ("new", "already red", "unknown", "random"):
        for _, recovered, first, passed, tests in [r for r in results if r[0] == kind]:
            spec, title = tests[0]
            print(f"\n[{kind}{', may be random' if recovered else ''}] {spec} › {title}" + (f" (and {len(tests) - 1} more like it)" if len(tests) > 1 else ""))
            if kind == "random":
                print("  It passed and failed on the same commit. Look for what it does not wait for.")
                continue
            if first is not now:
                print(f"  First failed in run {first['id']}, {first['at']}.")
            if not passed:
                print("  No earlier run that was read shows it passing, so there is no merge to suspect.")
                continue
            gap = passed["sha"], first["sha"]
            every = git("rev-list", "--first-parent", "..".join(gap)).split()
            print(f"  Passed on {gap[0][:10]}, failed on {gap[1][:10]}: {len(every)} merges, {len(merges[gap])} with app code.")
            why, found = "", [sha for _, sha in suspects[tests[0]]]
            if not found and (spec, gap) in by_file:
                why, found = " (from another test in this file)", [sha for _, sha in by_file[spec, gap]]
            elif not found:
                why, found = " (only because it is new: no merge shares text with the test)", (merges[gap] or every)[:3]
            for i, sha in enumerate(found, 1):
                print(f"  Suspect {i}{why}: {subject(sha)}")
            if not every:
                print("  Nothing was merged in between, so it probably fails at random.")
            for sha in git("rev-list", "--first-parent", "..".join(gap), "--", f"app/{spec}").split():
                print(f"  Also changed the test's own file: {subject(sha)}")


if __name__ == "__main__":
    sys.stdout.reconfigure(line_buffering=True)
    main()
