#!/usr/bin/env python3
"""Where do Legatum's changes wait? Read-only: asks GitHub (through `gh`) and our own job queue, and prints ranked lists.

  python3 tools/ops/constraints.py            measure the last 24 hours, print, and add a row to the ledger
  python3 tools/ops/constraints.py --dry-run  the same, without the ledger row

For every pull request merged in the window, the time from opening to live is cut into stages that
add up exactly, so the totals show where the time went. One cause can sit in several stages: rank causes, not stages. "draft" is the time before a pull
request was first marked ready: mostly building, though it can include idle time. Some times are
estimates. A push is when GitHub created that commit's first checks (its first CI run for the final
push), so time before a push that GitHub no longer shows (force-pushed away, or older than the last
20 commits) counts towards the next one. Going live is when the deploy workflow finished.
Runner figures come from an evenly spaced sample of CI runs, because reading every
run would use up the shared API allowance.
Jobs on our own machines come from `legatum-run waits`, where that command exists: why each one stayed there
instead of moving to a free machine, and the hours it waited and ran.
The ledger is a local file ($LEGATUM_CONSTRAINTS_DIR, default ~/.local/state/legatum-constraints).
"""
import argparse, concurrent.futures as cf, json, math, os, pathlib, shutil, subprocess, sys, time
from datetime import datetime, timedelta, timezone

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "gates"))
from peer_review import parse_comment

REPO = "samcorcos/legatum"
SAMPLE = 60
STAGES = {
    "draft": "Being built: not marked ready for the first time yet",
    "after_fail": "Ready, from a failed review until the next push",
    "merge_push": "Ready, until a push that contains a merge (usually newer master)",
    "other_push": "Ready, until any other push (more work, CI fixes)",
    "checks_and_review": "Final commit pushed, and neither CI nor review has passed yet",
    "ci_only": "Approved, waiting only for CI",
    "review_only": "CI is green, waiting only for review",
    "merge": "Green and approved, waiting for someone to merge",
    "deploy": "Merged, waiting for the site to update",
}


def when(s):
    return datetime.fromisoformat(s.replace("Z", "+00:00"))


def hours(a, b):
    return max(0.0, (b - a).total_seconds() / 3600)


def pct(values, q):
    v = sorted(values)
    return round(v[min(len(v) - 1, int(len(v) * q))], 2) if v else None


def gh(*args):
    r = subprocess.run(["gh", "api", *args], capture_output=True, text=True, timeout=50)
    if r.returncode:
        raise RuntimeError(f"gh api {args[0]}: {r.stderr.strip()[:300]}")
    return json.loads(r.stdout)


def actions(path):
    return gh(f"repos/{REPO}/actions/{path}")


# ---- pull requests ----------------------------------------------------------

def failed_reviews(pr):
    """When each review verdict of FAIL was posted, read the way the merge gate reads them."""
    out = []
    for c in pr["comments"]["nodes"]:
        parsed = parse_comment({"user": c["author"] or {}, "body": c["body"]})
        if parsed and "FAIL" in parsed[2].values():
            out.append(when(c["createdAt"]))
    return sorted(out)


def rework(prs):
    """How often review was done again. The stages spread this cost out, so they cannot show it.

    `first_failed`: the first reviewed commit got at least one FAIL, even if a later verdict passed it.
    `passed_then_replaced`: earlier reviewed commits with a peer PASS and no FAIL."""
    out = {"reviewed": 0, "first_failed": 0, "commits_reviewed": 0, "passed_then_replaced": 0}
    for pr in prs:
        heads = {}  # commit -> its verdicts, in the order the commits were first reviewed
        for c in sorted(pr["comments"]["nodes"], key=lambda c: c["createdAt"]):
            parsed = parse_comment({"user": c["author"] or {}, "body": c["body"]})
            if parsed:
                heads.setdefault(parsed[1], []).append(parsed[2])
        failed = ["FAIL" in [v for r in roles for v in r.values()] for roles in heads.values()]
        passed = [any(r.get("peer") == "PASS" for r in roles) for roles in heads.values()]
        out["reviewed"] += bool(heads)
        out["first_failed"] += failed[:1] == [True]
        out["commits_reviewed"] += len(heads)
        out["passed_then_replaced"] += sum(p and not f for p, f in list(zip(passed, failed))[:-1])
    return out


def before_final_push(opened, pushed, pr):
    """Cut opened -> final push at each push and each failed review. The parts always add up."""
    out = dict.fromkeys(("draft", "after_fail", "merge_push", "other_push"), 0.0)
    marked = pr["timelineItems"]["nodes"]
    start = min(max(when(marked[0]["createdAt"]), opened), pushed) if marked else opened
    out["draft"] = hours(opened, start)
    fails, merge = failed_reviews(pr), False
    for c in (n["commit"] for n in pr["history"]["nodes"]):
        merge |= c["parents"]["totalCount"] > 1
        final = c["oid"] == pr["headRefOid"]
        checks = c["checkSuites"]["nodes"]
        if not checks and not final:
            continue  # pushed together with a later commit
        end = pushed if final else min(when(checks[0]["createdAt"]), pushed)
        if end > start:
            failed = min((f for f in fails if start <= f < end), default=end)
            out["merge_push" if merge else "other_push"] += hours(start, failed)
            out["after_fail"] += hours(failed, end)
            start = end
        merge = False
    out["other_push"] += hours(start, pushed)
    return out


def stages(opened, pushed, ci, review, merged, pr, live=None):
    """Cut opened -> merged (-> live) into stages. All but "deploy" always add up to opened -> merged."""
    clamp = lambda t, low: min(max(t, low), merged)
    pushed = clamp(pushed, opened)
    ci, review = clamp(ci, pushed), clamp(review, pushed)
    first, ready = min(ci, review), max(ci, review)
    out = {**before_final_push(opened, pushed, pr), "checks_and_review": hours(pushed, first),
           "ci_only": hours(review, ci), "review_only": hours(ci, review), "merge": hours(ready, merged)}
    if live:
        out["deploy"] = hours(merged, live)
    return out


PR_QUERY = """query($q:String!,$after:String){search(query:$q,type:ISSUE,first:25,after:$after){
 pageInfo{hasNextPage endCursor} nodes{... on PullRequest{number createdAt mergedAt headRefOid mergeCommit{oid}
 timelineItems(first:1,itemTypes:READY_FOR_REVIEW_EVENT){nodes{... on ReadyForReviewEvent{createdAt}}}
 comments(last:100){totalCount nodes{createdAt body author{login}}}
 history:commits(last:20){totalCount nodes{commit{oid parents{totalCount} checkSuites(first:1){nodes{createdAt}}}}}
 commits(last:1){nodes{commit{statusCheckRollup{contexts(first:100){nodes{
  ... on CheckRun{name conclusion completedAt checkSuite{createdAt workflowRun{workflow{name}}}}}}}}}}}}}}"""


def all_comments(number):
    out, page = [], 1
    while True:
        rows = gh(f"repos/{REPO}/issues/{number}/comments?per_page=100&page={page}")
        out += [{"createdAt": r["created_at"], "body": r["body"] or "", "author": r["user"]} for r in rows]
        if len(rows) < 100:
            return out
        page += 1


def merged_prs(since):
    out, after = [], None
    while True:
        args = ["graphql", "-f", "query=" + PR_QUERY,
                "-f", f"q=repo:{REPO} is:pr is:merged merged:>={since:%Y-%m-%dT%H:%M:%SZ}"]
        page = gh(*args, *(["-f", "after=" + after] if after else []))["data"]["search"]
        for pr in page["nodes"]:
            if pr["comments"]["totalCount"] > len(pr["comments"]["nodes"]):
                pr["comments"]["nodes"] = all_comments(pr["number"])  # the first reviews are in the older ones
        out += page["nodes"]
        after = page["pageInfo"]["endCursor"]
        if not page["pageInfo"]["hasNextPage"]:
            return out


OPEN_QUERY = """query($after:String){repository(owner:"samcorcos",name:"legatum"){pullRequests(states:OPEN,first:50,after:$after){
 pageInfo{hasNextPage endCursor} nodes{number isDraft createdAt mergeable
 timelineItems(first:1,itemTypes:READY_FOR_REVIEW_EVENT){nodes{... on ReadyForReviewEvent{createdAt}}}
 commits(last:1){nodes{commit{status{context(name:"peer-review"){state}}
  checkSuites(last:50){nodes{status workflowRun{runNumber workflow{name}}
   checkRuns(last:5,filterBy:{checkName:"ci-ok",checkType:LATEST}){nodes{databaseId conclusion}}}}}}}}}}}"""


def ci_green(commit):
    """Did the newest CI run finish with ci-ok green? An older success never hides a newer run."""
    ci = [s for s in commit["checkSuites"]["nodes"]
          if s["workflowRun"] and s["workflowRun"]["workflow"]["name"] == "CI"]
    if not ci:
        return False
    # A rerun keeps its run number and sets the status back to unfinished.
    newest = max(ci, key=lambda s: s["workflowRun"]["runNumber"])
    last = max(newest["checkRuns"]["nodes"], key=lambda r: r["databaseId"], default=None)
    return newest["status"] == "COMPLETED" and bool(last) and last["conclusion"] == "SUCCESS"


def ready_prs():
    out, after = [], None
    while True:
        page = gh("graphql", "-f", "query=" + OPEN_QUERY,
                  *(["-f", "after=" + after] if after else []))["data"]["repository"]["pullRequests"]
        out += [pr for pr in page["nodes"] if not pr["isDraft"]]
        after = page["pageInfo"]["endCursor"]
        if not page["pageInfo"]["hasNextPage"]:
            return out


def open_prs(now):
    """The ready pull requests that have not merged. The stages above only see the ones that have."""
    prs = ready_prs()
    if any(pr["mergeable"] == "UNKNOWN" for pr in prs):
        time.sleep(5)  # GitHub works out conflicts only once asked
        prs = ready_prs()
    out = {"ready": len(prs), "conflict": [], "conflict_unknown": [], "approved_and_green": []}
    ages = []
    for pr in prs:
        marked, commit = pr["timelineItems"]["nodes"], pr["commits"]["nodes"][0]["commit"]
        ages.append(hours(when(marked[0]["createdAt"] if marked else pr["createdAt"]), now))
        ok = ((commit["status"] or {}).get("context") or {}).get("state") == "SUCCESS"
        if pr["mergeable"] == "CONFLICTING":
            out["conflict"].append(pr["number"])
        elif pr["mergeable"] != "MERGEABLE":
            out["conflict_unknown"].append(pr["number"])
        elif ok and ci_green(commit):
            out["approved_and_green"].append(pr["number"])
    return {**out, "age_h_p50": pct(ages, .5), "age_h_p90": pct(ages, .9)}


def approved(statuses, merged):
    """When the approval that led to the merge was first given. None if there was none.

    The gate rechecks an approved commit whenever someone comments, and posts "pending" and "success"
    again. Only a "failure" or "error" withdraws the approval, so only those restart the clock."""
    since = None
    for s in sorted((s for s in statuses if s["context"] == "peer-review"), key=lambda s: (when(s["created_at"]), s["id"])):
        if when(s["created_at"]) > merged:
            break
        if s["state"] == "success":
            since = since or when(s["created_at"])
        elif s["state"] != "pending":
            since = None
    return since


def statuses(sha):
    out, page = [], 1
    while True:
        rows = gh(f"repos/{REPO}/commits/{sha}/statuses?per_page=100&page={page}")
        out += rows
        if len(rows) < 100:
            return out
        page += 1


def landing(pr, history):
    """(pushed, ci green, approved) for the final commit, or None when one is missing."""
    rollup = pr["commits"]["nodes"][0]["commit"]["statusCheckRollup"]
    ctx = rollup["contexts"]["nodes"] if rollup else []
    ci = [c for c in ctx if c.get("checkSuite")
          and ((c["checkSuite"].get("workflowRun") or {}).get("workflow") or {}).get("name") == "CI"]
    green = [when(c["completedAt"]) for c in ci if c["name"] == "ci-ok" and c["conclusion"] == "SUCCESS"]
    ok = approved(history, when(pr["mergedAt"]))
    if not green or not ok:
        return None
    return min(when(c["checkSuite"]["createdAt"]) for c in ci), min(green), ok


def published(run):
    """Did this run update the site? The workflow also succeeds when it decides not to deploy."""
    if run["conclusion"] != "success" or run["head_branch"] != "master":
        return False
    return any(s["name"] == "Deploy to Cloudflare Pages" and s["conclusion"] == "success"
               for j in actions(f"runs/{run['id']}/jobs?per_page=100")["jobs"] for s in j["steps"])


def go_live(pr, deploys):
    """When this merge reached the site: a time, "waiting", or None if the merge needed no deploy.

    `deploys` are the workflow's runs, each marked with `published`. A deploy that a newer merge
    replaced goes live with the next one that published, which contains it."""
    sha = (pr["mergeCommit"] or {}).get("oid")
    own = [d for d in deploys if d["head_sha"] == sha]
    if not own:
        return None
    start = min(when(d["created_at"]) for d in own)
    done = [when(d["updated_at"]) for d in deploys if d["published"] and when(d["created_at"]) >= start]
    return min(done) if done else "waiting"


# ---- runners ----------------------------------------------------------------

def spaced(items, n):
    return items if len(items) <= n else [items[i * len(items) // n] for i in range(n)]


def job_times(jobs):
    """[(minutes waiting for a runner, minutes running, on a Mac)] for the jobs that ran."""
    out = []
    for j in jobs:
        if j["conclusion"] in (None, "skipped") or not j["started_at"] or not j["completed_at"]:
            continue
        wait, run = (60 * hours(when(a), when(b)) for a, b in
                     ((j["created_at"], j["started_at"]), (j["started_at"], j["completed_at"])))
        if run:
            out.append((wait, run, any(x.startswith("macos") for x in j.get("labels", []))))
    return out


def finished_last(run_jobs):
    """Which kind of job each run waited for at the end: [[kind, runs, hours after the next kind, minutes waiting, minutes running]]."""
    kinds = {}
    for jobs in run_jobs:
        ends = {}  # kind: its last job to finish. "map-3d (1 of 2)" is of the kind "map-3d".
        for j in jobs:
            if j["conclusion"] == "success" and j["name"] != "ci-ok":  # ci-ok only collects the others
                kind = j["name"].split(" (")[0]
                ends[kind] = max(ends.get(kind, j), j, key=lambda x: when(x["completed_at"]))
        order = sorted(ends, key=lambda k: when(ends[k]["completed_at"]))
        if len(order) > 1:
            last, before = ends[order[-1]], ends[order[-2]]
            kinds.setdefault(order[-1], []).append((hours(when(before["completed_at"]), when(last["completed_at"])),
                                                    60 * hours(when(last["created_at"]), when(last["started_at"])),
                                                    60 * hours(when(last["started_at"]), when(last["completed_at"]))))
    return sorted(([k, len(v), round(sum(x[0] for x in v), 1), pct([x[1] for x in v], .5), pct([x[2] for x in v], .5)]
                   for k, v in kinds.items()), key=lambda k: -k[2])


def runs(pool, workflow, since):
    base = f"workflows/{workflow}/runs?per_page=100&created=%3E%3D{since:%Y-%m-%dT%H:%M:%SZ}"
    first = actions(base)
    pages = range(2, min(10, -(-first["total_count"] // 100)) + 1)
    rest = pool.map(lambda p: actions(f"{base}&page={p}")["workflow_runs"], pages)
    return first["total_count"], first["workflow_runs"] + [r for page in rest for r in page]


def ci_facts(pool, all_runs, total):
    ended = [r for r in all_runs if r["conclusion"] in ("success", "failure", "cancelled")]
    sample = spaced(ended, SAMPLE)
    jobs = list(pool.map(lambda r: job_times(actions(f"runs/{r['id']}/jobs?per_page=100")["jobs"]), sample))
    spent = {"success": 0.0, "failure": 0.0, "cancelled": 0.0}
    for r, js in zip(sample, jobs):
        spent[r["conclusion"]] += sum(x[1] for x in js)
    whole = [js for r, js in zip(sample, jobs) if js and r["conclusion"] == "success"]
    wall = [60 * hours(when(r["run_started_at"]), when(r["updated_at"]))
            for r in ended if r["conclusion"] == "success" and r["run_attempt"] == 1]
    green = spaced([r for r in ended if r["conclusion"] == "success" and r["event"] == "pull_request"], SAMPLE)
    last = finished_last(pool.map(lambda r: actions(f"runs/{r['id']}/jobs?per_page=100")["jobs"], green))
    branches = {}
    for r in ended:
        if r["conclusion"] == "cancelled" and r["event"] == "pull_request":
            branches[r["head_branch"]] = branches.get(r["head_branch"], 0) + 1
    used = sum(spent.values())
    waits = {mac: [x[0] for js in jobs for x in js if x[2] is mac] for mac in (True, False)}
    return {"runs": total, "runs_read": len(all_runs),
            "cancelled_runs": sum(r["conclusion"] == "cancelled" for r in ended),
            "wall_min_p50": pct(wall, .5), "wall_min_p90": pct(wall, .9),
            "longest_job_min_p50": pct([max(x[1] for x in js) for js in whole], .5),
            "longest_wait_min_p50": pct([max(x[0] for x in js) for js in whole], .5),
            "mac_wait_min": [pct(waits[True], .5), pct(waits[True], .9)],
            "linux_wait_min": [pct(waits[False], .5), pct(waits[False], .9)],
            "finished_last": last, "green_runs_sampled": len(green),
            "cancelled_share_of_runner_time": round(spent["cancelled"] / used, 2) if used else None,
            "failed_share_of_runner_time": round(spent["failure"] / used, 2) if used else None,
            "most_cancelled": sorted(branches.items(), key=lambda b: -b[1])[:3], "sampled_runs": len(sample)}


# ---- our own machines --------------------------------------------------------

def queue_ok(own):
    """Whether the job queue's answer has every field the report uses, with the right type."""
    def has(x, fields):
        return isinstance(x, dict) and all(type(x.get(k)) in kinds for k, kinds in fields.items())
    cause = {"why": (str,), "example": (str,), "jobs": (int,), "offers": (int,), "waited_h": (int, float), "ran_h": (int, float)}
    return has(own, {"went": (int,), "host_missing": (bool,), "causes": (list,)}) and all(
        has(x, cause) and math.isfinite(x["waited_h"] + x["ran_h"]) for x in own["causes"])


def own_machines(window):
    """Why jobs stayed on our own machines. None where there is no job queue, {} when it could not be read."""
    tool = shutil.which("legatum-run") or shutil.which("legatum-run", path=os.path.expanduser("~/.local/bin"))
    if not tool:
        return None
    try:
        r = subprocess.run([tool, "waits", "--hours", str(window), "--json"], capture_output=True, text=True, timeout=45)
        own = json.loads(r.stdout)
        if r.returncode or not queue_ok(own):
            return {}
        own["causes"].sort(key=lambda x: (-x["waited_h"] - x["ran_h"], -x["offers"]))
        return own
    except (OSError, ValueError, subprocess.TimeoutExpired):
        return {}


def own_report(own):
    if own is None:
        return []
    if not own:
        return ["", "Our own machines: the job queue could not be read, so what waits there is unknown."]
    out = ["", f"Our own machines: {own['went']} jobs moved to rented ones. Why the others stayed, most hours first:"]
    if own["host_missing"]:
        out.append("  one machine did not answer, so these are too low")
    for x in own["causes"]:
        out.append(f"  {x['waited_h']:6.1f} h waiting, {x['ran_h']:6.1f} h running, {x['jobs']} jobs, kept back {x['offers']} times: {x['why']}\n"
                   f"             such as: {' '.join(x['example'].split())[:90]}")
    return out


# ---- report -----------------------------------------------------------------

def measure(now, window):
    since = now - timedelta(hours=window)
    with cf.ThreadPoolExecutor(8) as pool:
        # Not submitted to the pool: runs() itself waits on pool workers.
        prs_later, open_later = pool.submit(merged_prs, since), pool.submit(open_prs, now)
        own_later = pool.submit(own_machines, window)
        total, ci_runs = runs(pool, "ci.yml", since)
        _, deploys = runs(pool, "deploy-web.yml", since)
        ci = ci_facts(pool, ci_runs, total)
        for d, live in zip(deploys, pool.map(published, deploys)):
            d["published"] = live
        prs = prs_later.result()
        histories = list(pool.map(lambda pr: statuses(pr["headRefOid"]), prs))
    cut, skipped, undeployed = [], 0, 0
    for pr, history in zip(prs, histories):
        land = landing(pr, history)
        if not land:
            skipped += 1
            continue
        live = go_live(pr, deploys)
        if live == "waiting":
            undeployed, live = undeployed + 1, now
        cut.append((pr["number"], stages(when(pr["createdAt"]), *land, when(pr["mergedAt"]), pr, live)))
    table = {}
    for s in STAGES:
        v = [(c[s], n) for n, c in cut if s in c]
        table[s] = {"total_h": round(sum(x for x, _ in v), 1), "p50_h": pct([x for x, _ in v], .5),
                    "p90_h": pct([x for x, _ in v], .9), "worst": [n for _, n in sorted(v, reverse=True)[:3]]}
    return {"at": now.isoformat(timespec="seconds"), "window_h": window, "merged": len(prs),
            "unreadable": skipped, "long": sum(pr["history"]["totalCount"] > len(pr["history"]["nodes"]) for pr in prs), "undeployed": undeployed, "stages": table, "rework": rework(prs), "ci": ci, "open": open_later.result(),
            "own_machines": own_later.result()}


def earlier(rows, now, back=24):
    """The ledger row closest to `back` hours ago, if one is within 3 hours of it."""
    target = now - timedelta(hours=back)
    near = [(abs((when(r["at"]) - target).total_seconds()), i) for i, r in enumerate(rows)]
    return rows[min(near)[1]] if near and min(near)[0] <= 3 * 3600 else None


def report(row, old):
    ci = row["ci"]
    out = [f"{row['merged']} pull requests merged in {row['window_h']} h ({row['unreadable']} lacked check times and are left out). "
           f"{row['undeployed']} not on the site yet, counted up to now. "
           f"{row['long']} have more than 20 commits, so their early pushes are not seen.",
           "", "Hours by stage, all pull requests added up, largest first:"]
    for name, s in sorted(row["stages"].items(), key=lambda kv: -kv[1]["total_h"]):
        was = f", was {old['stages'][name]['total_h']} h a day ago" if old and name in old["stages"] else ""
        out.append(f"  {s['total_h']:7.1f} h  {STAGES[name]}{was}\n"
                   f"             typical {s['p50_h']} h, slowest tenth {s['p90_h']} h, worst {s['worst']}")
    w, was = row["rework"], (old or {}).get("rework")
    n = max(w["reviewed"], 1)
    out += ["", "Work done more than once (its cost is spread over the stages above):",
            f"  first reviewed commit got at least one FAIL: {w['first_failed']} of {w['reviewed']} pull requests ({w['first_failed'] / n:.0%})"
            + (f", was {was['first_failed']} of {was['reviewed']} a day ago" if was else ""),
            f"  commits reviewed per pull request: {w['commits_reviewed'] / n:.1f}",
            f"  commits with a peer PASS and no FAIL, replaced and reviewed again: {w['passed_then_replaced']}"]
    o = row["open"]
    out += ["", f"Open and ready now: {o['ready']}, typical age {o['age_h_p50']} h, slowest tenth {o['age_h_p90']} h",
            f"  conflict with master: {o['conflict'] or 'none'}"
            + (f" (GitHub has not said for {o['conflict_unknown']})" if o["conflict_unknown"] else ""),
            f"  approved, green and not merged: {o['approved_and_green'] or 'none'}"]
    was = f" (a day ago {old['ci']['wall_min_p50']} / {old['ci']['wall_min_p90']})" if old else ""
    share = lambda x: "unknown" if x is None else f"{x:.0%}"
    out += ["", f"CI: {ci['runs']} runs, {ci['cancelled_runs']} of the latest {ci['runs_read']} cancelled",
            f"  successful run: typical {ci['wall_min_p50']} min, slowest tenth {ci['wall_min_p90']} min{was}",
            f"  inside one run: longest job {ci['longest_job_min_p50']} min, longest wait for a runner {ci['longest_wait_min_p50']} min",
            f"  finished last in {ci['green_runs_sampled']} green pull request runs: " + ("; ".join(
                f"{k} {n} times, {h} h after the next kind (typically waited {w} min, ran {m})"
                for k, n, h, w, m in ci["finished_last"][:3]) or "unknown"),
            f"  one job's wait for a runner, typical / slowest tenth: Mac {ci['mac_wait_min'][0]} / {ci['mac_wait_min'][1]} min, "
            f"other {ci['linux_wait_min'][0]} / {ci['linux_wait_min'][1]} min",
            f"  runner time on cancelled runs {share(ci['cancelled_share_of_runner_time'])}, on failed runs "
            f"{share(ci['failed_share_of_runner_time'])} (sample of {ci['sampled_runs']} runs)",
            f"  most cancelled branches: {', '.join(f'{b} {n}' for b, n in ci['most_cancelled']) or 'none'}"]
    out += own_report(row["own_machines"])
    return "\n".join(out)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--hours", type=int, default=24)
    ap.add_argument("--dry-run", action="store_true", help="do not write the ledger")
    a = ap.parse_args()
    ledger = pathlib.Path(os.environ.get("LEGATUM_CONSTRAINTS_DIR", "~/.local/state/legatum-constraints")).expanduser() / "ledger.jsonl"
    rows = [json.loads(l) for l in ledger.read_text().splitlines() if l.strip()] if ledger.exists() else []
    now = datetime.now(timezone.utc)
    try:
        row = measure(now, a.hours)
    except (RuntimeError, subprocess.TimeoutExpired) as e:
        sys.exit(f"Could not measure: {e}")
    print(report(row, earlier([r for r in rows if r["window_h"] == a.hours], now)))
    if not a.dry_run:
        ledger.parent.mkdir(parents=True, exist_ok=True)
        with ledger.open("a") as f:
            f.write(json.dumps(row) + "\n")


if __name__ == "__main__":
    main()
