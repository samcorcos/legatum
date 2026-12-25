#!/usr/bin/env python3
"""The screenshot tour's plan and its summary, for run.sh.

tour.py plan SIZES [PAGE...]     one line per picture, in the order to take them: size, page (a tab between). SIZES is
                                 "320 390". Only the pages named, if any are: here, or in the text of the pull request CI
                                 runs for, on a line "Screens: race, city". Fails if a name is no page.
tour.py summary PLAN RESULTS     what became of the plan, from the lines run.sh wrote ("ok" or "FAILED", size, page,
                                 seconds). Exits 1 unless every picture in the plan was taken.
"""
import json
import os
import re
import sys
from pathlib import Path


def pages(folder):
    """Every TourPage of the Swift files here, in order: its name and which of its flags are true."""
    found = []
    for file in sorted(folder.glob("*.swift")):
        text = re.sub(r"^\s*//.*$", "", file.read_text(encoding="utf-8"), flags=re.M)
        for name, options in re.findall(r'\bTourPage\("([^"]*)"(.*?)\bopen:', text, flags=re.S):
            found.append((name, {f for f in ("keeps", "once", "slow") if re.search(rf"\b{f}: *true\b", options)}))
    return found


def asked(text):
    """The names on the "Screens:" lines of a pull request's text. Anyone may write that text: nothing but plain names is
    given back, and what is not one comes back as "?"."""
    lines = re.findall(r"^[ \t]*Screens:(.*)$", text.replace("\r", "\n"), flags=re.M | re.I)
    words = [word for line in lines for word in re.split(r"[\s,]+", line) if word]
    return [word if re.fullmatch(r"[a-z0-9-]{1,60}", word) else "?" for word in words]


def pull_request():
    """The text of the pull request this CI run is for, from the event GitHub leaves on the runner's disk."""
    path = os.environ.get("GITHUB_EVENT_PATH")
    if not path or not Path(path).is_file():
        return ""
    event = json.loads(Path(path).read_text(encoding="utf-8"))
    return (event.get("pull_request") or {}).get("body") or ""


def plan(sizes, named, listed):
    """The pages at every size, the slow ones last: a run that is cut off loses the fewest."""
    # A page that keeps what the one before it left stays right behind it, and brings it along when named.
    groups = []
    for name, flags in listed:
        if "keeps" not in flags or not groups:
            groups.append([])
        groups[-1].append((name, flags))
    if named:
        groups = [group[: max(i for i, (name, _) in enumerate(group) if name in named) + 1]
                  for group in groups if any(name in named for name, _ in group)]
    groups.sort(key=lambda group: any("slow" in flags for _, flags in group))
    only = "390" if "390" in sizes else sizes[-1]
    return [(size, name) for size in sizes for group in groups for name, flags in group
            if "once" not in flags or size == only]


def summary(wanted, results):
    """The lines to print, and whether every picture was taken."""
    done = {(size, page): (state, int(seconds)) for state, size, page, seconds in results}
    lines, good = [], True
    for size in dict.fromkeys(size for size, _ in wanted):
        mine = [page for at, page in wanted if at == size]
        failed = [p for p in mine if done.get((size, p), ("",))[0] == "FAILED"]
        missed = [p for p in mine if (size, p) not in done]
        spent = sum(done[size, p][1] for p in mine if (size, p) in done)
        lines.append(f"{size} pt: {len(mine) - len(failed) - len(missed)} of {len(mine)} pictures taken, "
                     f"{len(failed)} failed, {len(missed)} not reached, {spent} s")
        if failed:
            lines.append("  Failed: " + " ".join(failed))
        if missed:
            lines.append("  Not reached: " + " ".join(missed))
        good = good and not failed and not missed
    slowest = sorted(done.items(), key=lambda d: -d[1][1])[:8]
    lines.append("Slowest: " + ", ".join(f"{page}-{size} {seconds} s" for (size, page), (_, seconds) in slowest))
    return lines, good


def rows(path):
    return [line.split("\t") for line in Path(path).read_text().splitlines()]


if __name__ == "__main__":
    if sys.argv[1] == "plan":
        listed = pages(Path(__file__).parent)
        named = sys.argv[3:] or asked(pull_request())
        wrong = [name for name in named if name not in dict(listed)]
        if wrong:
            sys.exit(f"Not a page of the tour: {' '.join(wrong)}\nThe pages: {' '.join(name for name, _ in listed)}")
        for row in plan(sys.argv[2].split(), named, listed):
            print("\t".join(row))
    else:
        text, everything = summary(rows(sys.argv[2]), rows(sys.argv[3]))
        print("\n".join(text))
        sys.exit(0 if everything else 1)
