#!/usr/bin/env python3
"""The screenshot tour's plan and its summary, for run.sh.

tour.py plan SIZES [PAGE...]     one line per picture, in the order to take them: pass, size, page (tabs between).
                                 SIZES is "320 390"; with pages named, only those, at every size.
tour.py summary PLAN RESULTS     what became of the plan, from the lines run.sh wrote ("ok" or "FAILED", size, page,
                                 seconds). Exits 1 unless every picture in the plan was taken.
"""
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


def plan(sizes, named, listed):
    """The quick pages at every size, then the slow ones: a run that is cut off loses the fewest."""
    if named:
        flags = dict(listed)
        listed = [(name, flags.get(name, set()) - {"once"}) for name in named]
    # A page that keeps what the one before it left stays right behind it.
    groups = []
    for name, flags in listed:
        if "keeps" not in flags or not groups:
            groups.append([])
        groups[-1].append((name, flags))
    only = "390" if "390" in sizes else sizes[-1]
    out = []
    for step in ("quick", "slow"):
        for size in sizes:
            for group in groups:
                if any("slow" in flags for _, flags in group) == (step == "slow"):
                    out += [(step, size, name) for name, flags in group if "once" not in flags or size == only]
    return out


def summary(wanted, results):
    """The lines to print, and whether every picture was taken."""
    done = {(size, page): (state, int(seconds)) for state, size, page, seconds in results}
    lines, good = [], True
    for size in dict.fromkeys(size for _, size, _ in wanted):
        mine = [page for _, at, page in wanted if at == size]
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
        for row in plan(sys.argv[2].split(), sys.argv[3:], pages(Path(__file__).parent)):
            print("\t".join(row))
    else:
        text, everything = summary(rows(sys.argv[2]), rows(sys.argv[3]))
        print("\n".join(text))
        sys.exit(0 if everything else 1)
