---
name: legatum-colab-gpu
description: Run Legatum jobs that need a GPU on Google Colab (T4/L4/A100/H100/G4) via the local `colab --auth=adc` CLI. The AlphaZero research program has first call on it; other GPU uses are PyTorch training, MIT-licensed audio generation (ACE-Step v1.5) and approved offline vision/asset experiments. Load before starting any Colab session. Never use Colab for CPU work or to relieve a busy host: builds, tests and CPU sweeps run on Hetzner, the MacBook or managed EC2, and paired AI benchmarks on GitHub Actions (`legatum-ai-bench`).
---

# GPU jobs on Google Colab (`colab --auth=adc`)

The maintainer's environments can run Google Colab GPU sessions from the command line via `~/.local/bin/colab` (`google-colab-cli`, using Application Default Credentials `--auth=adc`).

**Colab is for GPU jobs only (user, 2026-12-30, `docs/design/decisions/2026-12/30-colab-is-for-gpu-jobs-only.md`).** The AlphaZero research program has first call on it. Never start a Colab CPU runtime, and never run CPU-only work on a Colab GPU runtime. A busy host, a full disk or an unavailable GitHub Actions is not a reason to use Colab. The CPU steps inside a GPU job, such as building its library or stepping games to feed the network, are part of that job.

## Where each job runs

| Workload | Use | Why |
| --- | --- | --- |
| AlphaZero research, PyTorch training (`value_fn` MLP, tactical RL, offline calibration/distillation) | **Colab GPU (`L4` / `A100` / `H100`)** | Fast CUDA training; `L4` also has 12 vCPUs and 52 GB RAM to step games for the network it is training. |
| Offline MIT-licensed audio generation (`ACE-Step v1.5` per `docs/design/sound-sources.md`) | **Colab GPU (`T4` / `L4`)** | `T4` (16 GB VRAM) generates 15 stings in ~3 minutes. |
| Approved offline art/vision pilots (only open-licence weights approved in design review) | **Colab GPU (`L4` / `A100` / `G4`)** | High VRAM (`24–96 GB`) for diffusion/LoRA experiments. |
| Paired `legatum-sim` benchmarks, win-rate gates and faction censuses | **GitHub Actions (`ai-bench.yml`)** | Free on this public repo; up to 20 × 4-vCPU `ubuntu-24.04-arm` runners in parallel. |
| Builds, `cargo test`, scripts, local simulations, counterfactual sweeps (`op_opportunity_bench`) and CPU-only data generation | **Hetzner, the MacBook, or managed EC2 (`~/.local/bin/legatum-run`)** | They need no GPU. If the hosts are busy, wait for a slot or use the managed EC2 route. |

> **Design rule:** Never ship PyTorch or require a GPU in the browser. Any learned model targeting `crates/ai/` must export quantized integer weights (`i8`/`i32` with `i64` accumulators) and pass per-decision golden-vector parity tests (native = WASM), full-game paired gates, and Pillar 5/6 checks. See `docs/neural-tactical-ai.md`.

## CLI & Auth Check

Always pass `--auth=adc` **before** the subcommand (and redirect `</dev/null` in headless scripts so `colab new`/`ssh` never blocks on stdin). Check availability first (costs zero compute):

```sh
~/.local/bin/colab --auth=adc usage </dev/null
~/.local/bin/colab --auth=adc sessions </dev/null
```

Use the explicit `colab --auth=adc` workflow below so allocation, upload filtering, and session teardown are verified directly (if a host provides a convenience wrapper, still verify clean export of checked-in files and explicit session teardown via `colab --auth=adc sessions`). If `~/.local/bin/colab` is missing or auth fails, report it rather than improvising a workaround.

## Recommended Workflow (Safe Auto-Cleanup)

Prefer **`colab ssh`** over `colab exec` for multi-minute jobs (`colab exec` uses a Jupyter websocket that can drop on long silent steps). Always use a **unique session name and isolated `--config` file per invocation**, track allocation ownership explicitly, exit before uploading if allocation fails, and stop only the session this invocation created. When transferring repository source instead of cloning from GitHub, export only checked-in public files (e.g., `git archive --format=tar.gz HEAD` or `git ls-files -z`) so ignored or untracked files such as `.env` or private tapes never leave the host:

```sh
#!/usr/bin/env bash
set -euo pipefail
COLAB="${COLAB:-$HOME/.local/bin/colab}"
SESSION="legatum-exp-$(date +%Y%m%d-%H%M%S)-$$"
CFG="/tmp/colab-${SESSION}.json"
ALLOCATED=0
ENDPOINT=""

cleanup() {
  local exit_rc=$?
  local teardown_ok=1
  if [ "$ALLOCATED" = "1" ]; then
    local stop_rc=0 sessions_rc=0 sessions_out=""
    local target="${ENDPOINT:-$SESSION}"
    "$COLAB" --auth=adc --config "$CFG" stop -s "$SESSION" </dev/null || stop_rc=$?
    if [ "$stop_rc" -ne 0 ] && [ -n "$ENDPOINT" ] && [ "$ENDPOINT" != "$SESSION" ]; then
      stop_rc=0
      "$COLAB" --auth=adc --config "$CFG" stop -s "$ENDPOINT" </dev/null || stop_rc=$?
    fi
    sessions_out="$("$COLAB" --auth=adc --config "$CFG" sessions </dev/null 2>&1)" || sessions_rc=$?
    if [ -z "$ENDPOINT" ] || [ "$stop_rc" -ne 0 ] || [ "$sessions_rc" -ne 0 ]; then
      teardown_ok=0
    elif printf '%s\n' "$sessions_out" | grep -Fq "$ENDPOINT"; then
      teardown_ok=0
    elif printf '%s\n' "$sessions_out" | grep -Fq "[$SESSION]"; then
      teardown_ok=0
    fi
    if [ "$teardown_ok" -ne 1 ]; then
      echo "ERROR: could not verify teardown (session=$SESSION endpoint=${ENDPOINT:-unknown} stop_rc=$stop_rc sessions_rc=$sessions_rc)." >&2
      echo "Config preserved at $CFG. Stop manually with: $COLAB --auth=adc --config $CFG stop -s $target" >&2
      [ "$exit_rc" -eq 0 ] && exit_rc=1
      exit "$exit_rc"
    fi
  fi
  rm -f "$CFG" "${CFG}.lock"
  exit "$exit_rc"
}
trap cleanup EXIT

# GPU runtimes only: L4 first, then T4 high-mem. Never fall back to a CPU runtime.
if "$COLAB" --auth=adc --config "$CFG" new -s "$SESSION" --gpu L4 </dev/null; then
  ALLOCATED=1
elif "$COLAB" --auth=adc --config "$CFG" new -s "$SESSION" --gpu T4 --high-mem </dev/null; then
  ALLOCATED=1
fi
if [ "$ALLOCATED" != "1" ]; then
  echo "ERROR: failed to allocate a Colab GPU runtime for $SESSION" >&2
  exit 1
fi

ENDPOINT="$(python3 -c 'import json,sys
try:
  print(json.load(open(sys.argv[1])).get(sys.argv[2], {}).get("endpoint", ""))
except Exception:
  pass' "$CFG" "$SESSION" 2>/dev/null || true)"
if [ -z "$ENDPOINT" ]; then
  echo "ERROR: failed to capture allocated endpoint from $CFG for $SESSION" >&2
  exit 1
fi

# Stop here if the runtime has no working CUDA GPU. Several trainers pick the CPU by themselves when CUDA is
# missing, so also pass `--device cuda` to any script that has that option.
"$COLAB" --auth=adc --config "$CFG" ssh -s "$SESSION" -- 'python3 -c "import sys, torch; sys.exit(0 if torch.cuda.is_available() else \"No CUDA GPU: stopping\")"' </dev/null

"$COLAB" --auth=adc --config "$CFG" upload -s "$SESSION" local_script.py /content/local_script.py </dev/null
"$COLAB" --auth=adc --config "$CFG" ssh -s "$SESSION" -- 'python3 -u /content/local_script.py' </dev/null
"$COLAB" --auth=adc --config "$CFG" download -s "$SESSION" /content/out.json ./out.json </dev/null
```

## Operational Gotchas (Learned in Practice)

1. **Always stop your own VM when finished:** Use a unique session name and isolated `--config` per run, and verify your session is gone on exit (never `stop --all`, since other agents on the same account may legitimately own active sessions). Never leave idle VMs running.
2. **Concurrency, stdin, & 503 fallbacks:** Redirect `</dev/null` on headless `colab` calls to avoid stdin hangs, and isolate `--config <path>` so parallel agents do not race on shared local session state. Tier availability varies under contention and may return precondition-failed or HTTP 503; fall back `L4 -> T4 --high-mem`, and if no GPU is free, wait or report it; never take a CPU runtime (`L4` gives 12 vCPUs and `T4 --high-mem` gives 8 vCPUs, vs. plain `T4`'s 2 vCPUs).
3. **Never leak personal account details on GitHub:** Do not post personal compute-unit balances, quota numbers, hostnames/IPs, or credentials in issues, PRs, or committed docs (`AGENTS.md`).
4. **Licence & provenance gates:** Before generating shippable art or audio, verify model weights licences against `docs/design/sound-sources.md` (e.g., `ACE-Step v1.5` MIT is approved; `Stable Audio Open` and `MusicGen` are rejected) or `legatum-art`, and record model commit/weights SHA-256, prompt, and seed for every generated asset.
5. **Prepaid Colab units are pre-approved for GPU jobs (decision 2026-12-26; limited to GPU jobs 2026-12-30):** No per-issue approval is needed to use prepaid subscription units for a job that needs a GPU. Never incur overage charges or buy extra units without the maintainer's approval; any other paid cloud compute still needs per-issue approval with a cap.
6. **Public, self-play, or approved data only:** Upload only checked-in public files (exported cleanly via `git archive` / `git ls-files`, never raw directory tars that can include `.env` or untracked files), synthetic/self-play data generated from public code, or explicitly approved data. Never upload unapproved recorded player games, private tapes, tokens, or account identifiers.
7. **AlphaZero comes first:** Before starting another GPU job, check `sessions` and do not take a GPU the AlphaZero program needs. Keep private-tape checks and Metal/native visual checks on local hosts.
8. **Trained weights need provenance:** Record trainer commit, data hash, seed and weights SHA-256 before any weight is used in a gate.
