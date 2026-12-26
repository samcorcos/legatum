---
name: legatum-colab-gpu
description: Use Google Colab cloud GPUs (T4, L4, A100, H100, G4 Blackwell) and TPUs via the local `colab --auth=adc` CLI for offline GPU workloads in Legatum — PyTorch neural evaluators and tactical RL training, MIT-licensed audio generation (ACE-Step v1.5), and approved offline vision/asset experiments. Load whenever planning or running GPU-accelerated experiments so agents know cloud GPUs are available alongside GitHub Actions CPUs (`legatum-ai-bench`) and historic gameplay recordings.
---

# Offline Cloud GPUs via Google Colab (`colab --auth=adc`)

Alongside parallel CPU runners on GitHub Actions ([`legatum-ai-bench`](../legatum-ai-bench/SKILL.md)) and historic playtest recordings, the maintainer's local environment provides headless Google Colab GPU/TPU access via `~/.local/bin/colab` (`google-colab-cli`) with Application Default Credentials (`--auth=adc`).

## When to Use Colab GPUs vs. GitHub Actions CPUs

| Workload | Use | Why |
| --- | --- | --- |
| Pure CPU `legatum-sim` benchmarks, paired win-rate gates, faction censuses | **GitHub Actions (`ai-bench.yml`)** | Free on this public repo; up to 20 × 4-vCPU `ubuntu-24.04-arm` runners in parallel. |
| Heavy self-play counterfactual sweeps (`op_opportunity_bench`) & high-CPU data generation | **Colab (`--high-mem` CPU / `L4`)** | Keeps the private dev server free for concurrent agent builds and tests; `L4` also gives 12 vCPUs + 52 GB RAM. |
| PyTorch training (`value_fn` MLP, Entity-Attention tactical RL, offline calibration/distillation) | **Colab GPU (`L4` / `A100` / `H100`)** | Fast CUDA training; `L4` also gives 12 vCPUs + 52 GB RAM for Rust `rayon` arena stepping alongside GPU PPO. |
| Offline MIT-licensed audio generation (`ACE-Step v1.5` per `docs/design/sound-sources.md`) | **Colab GPU (`T4` / `L4`)** | `T4` (16 GB VRAM) generates 15 stings in ~3 minutes. |
| Approved offline art/vision pilots (only open-licence weights approved in design review) | **Colab GPU (`L4` / `A100` / `G4`)** | High VRAM (`24–96 GB`) for diffusion/LoRA experiments. |

> **Design rule:** Never ship PyTorch or require a GPU in the browser. Any learned model targeting `crates/ai/` must export quantized integer weights (`i8`/`i32` with `i64` accumulators) and pass per-decision golden-vector parity tests (native = WASM), full-game paired gates, and Pillar 5/6 checks. See `docs/neural-tactical-ai.md`.

## CLI & Auth Check

Always pass `--auth=adc` **before** the subcommand. Check availability first (costs zero compute):

```sh
~/.local/bin/colab --auth=adc usage
~/.local/bin/colab --auth=adc sessions
```

If `~/.local/bin/colab` is missing or auth fails, report it rather than improvising a workaround.

## Recommended Workflow (Safe Auto-Cleanup)

Prefer **`colab ssh`** over `colab exec` for multi-minute jobs (`colab exec` uses a Jupyter websocket that can drop on long silent steps). Always use a **unique session name per invocation**, track allocation ownership explicitly, exit before uploading if allocation fails, and stop only the session this invocation created:

```sh
#!/usr/bin/env bash
set -euo pipefail
COLAB="${COLAB:-$HOME/.local/bin/colab}"
SESSION="legatum-exp-$(date +%Y%m%d-%H%M%S)-$$"
ALLOCATED=0

cleanup() {
  if [ "$ALLOCATED" = "1" ]; then
    "$COLAB" --auth=adc stop -s "$SESSION" >/dev/null 2>&1 || true
    # Verify this invocation's session is gone (other agents may have active sessions).
    if "$COLAB" --auth=adc sessions 2>/dev/null | grep -Fq "[$SESSION]"; then
      echo "WARN: session $SESSION still listed after stop" >&2
    fi
  fi
}
trap cleanup EXIT

# Fallback order when a tier has temporary HTTP 503 capacity:
for GPU in L4 T4; do
  if "$COLAB" --auth=adc new -s "$SESSION" --gpu "$GPU"; then
    ALLOCATED=1
    break
  fi
  sleep 2
done
if [ "$ALLOCATED" != "1" ]; then
  echo "ERROR: failed to allocate a Colab GPU for $SESSION" >&2
  exit 1
fi

"$COLAB" --auth=adc upload -s "$SESSION" local_script.py /content/local_script.py
"$COLAB" --auth=adc ssh -s "$SESSION" -- 'python3 -u /content/local_script.py'
"$COLAB" --auth=adc download -s "$SESSION" /content/out.json ./out.json
```

## Operational Gotchas (Learned in Practice)

1. **Always stop your own VM when finished:** Use a unique session name per run and verify that your session is no longer listed in `colab --auth=adc sessions` on exit (never `stop --all`, since other agents may legitimately have active sessions). Never leave idle GPU VMs running.
2. **Concurrency & 503 fallbacks:** Colab may cap concurrent GPU VMs (typically 2) or return HTTP 503 on a specific tier (`A100`/`H100`/`G4`); build a fallback loop (`L4 → T4` for inference/audio; `L4` preferred when stepping Rust `rayon` arenas because `L4` has 12 vCPUs vs. `T4`'s 2 vCPUs).
3. **Never leak personal account details on GitHub:** Do not post personal compute-unit balances, quota numbers, or credentials in issues, PRs, or committed docs (`AGENTS.md`).
4. **Licence & provenance gates:** Before generating shippable art or audio, verify model weights licences against `docs/design/sound-sources.md` (e.g., `ACE-Step v1.5` MIT is approved; `Stable Audio Open` and `MusicGen` are rejected) or `legatum-art`, and record model commit/weights SHA-256, prompt, and seed for every generated asset.
5. **Prepaid Colab units are pre-approved (decision 2026-12-26):** Prepaid subscription Colab compute units may be used without per-issue approval for Legatum GPU training, heavy self-play sweeps, and experiments. Never incur overage charges or buy extra units without the maintainer's approval; any other paid cloud compute still needs per-issue approval with a cap.
6. **Public, self-play, or approved data only:** Upload only checked-in public files, synthetic/self-play data generated from public code, or explicitly approved data. Never upload unapproved recorded player games, private tapes, tokens, or account identifiers.
7. **Match workload to platform:** Use Colab for GPU training, offline audio/art generation, and heavy self-play counterfactual sweeps. Keep standard paired `legatum-sim` benchmarks and censuses on GitHub Actions (`ai-bench.yml`), and keep the private dev server focused on agent development, builds, tests, and short private-tape checks.
8. **Trained weights need provenance:** Record trainer commit, data hash, seed and weights SHA-256 before any weight is used in a gate.
