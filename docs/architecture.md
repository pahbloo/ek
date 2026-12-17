# Architecture

```
 host (the human's machine or a server)
 ┌──────────────────────────────────────────────────────────┐
 │ ek (motor)                                               │
 │  - reads .ek/ in the repository                          │
 │  - keeps API key and approved policy hash OUTSIDE        │
 │  - model proxy: agents call the model through it         │
 │  - records cost per call                                 │
 │  - starts and stops loops; applies brakes                │
 │                                                          │
 │   ┌──────────────── cage (container) ───────────────┐    │
 │   │ repository mounted                              │    │
 │   │ loops run agents here                           │    │
 │   │ network: only what .ek/policy.toml allows       │    │
 │   └─────────────────────────────────────────────────┘    │
 └──────────────────────────────────────────────────────────┘
```

## In the repository (`.ek/`)

| Path | Owner | What |
| --- | --- | --- |
| `goal.md` | human | purpose and measures |
| `policy.toml` | human | cage rules, cost cap, what needs approval |
| `ek.toml` | human | non-secret config: spec path, models, schedules |
| `checklist.md` | supervisor | what every project must settle before coding |
| `ledger.csv` | motor | one line per model call: tokens and cost |
| `questions/` | loops ask, human answers | one file per question |
| `journal/` | loops write | feed, daily summary, weekly article |
| `loops/` | supervisor | one file per loop: purpose, trigger, agent runtime, mode and model, instructions (crutches marked adjustable) |

## Outside the repository

| What | Where |
| --- | --- |
| API keys | environment variables or the OS keychain |
| Approved policy hash | ek's config directory on the host, never mounted in the cage |
| MCP servers | started by the motor outside the cage; policy says which loop may use which |

## Cage

The cage is built from the repository's `.devcontainer/` when present, so
developers and agents share one environment. The isolation rules (network,
mounts, permissions) come from the policy, applied by the motor, never from
the devcontainer: an agent can edit the devcontainer, so it must not be able to
loosen its own cage that way. Works with Podman or Docker, on Linux and on
Windows through WSL2.

## Updates

Each ek release carries notes written for harnesses to read. The supervisor
reads them, judges what fits the project, and proposes changes like any other
change. A harness may suggest a lesson back to the seed; the suggestion appears
in the journal and only a human sends it.

## Agents in the cage

Loops do not contain an agent loop of their own. Each loop starts an existing
agent runtime in the cage (for example DeepSeek Harness, OpenCode or Claude
Code), named in its `.ek/loops/` file with the mode and the model. The runtime
handles turns, tools, context compaction and session history; ek gives it the
task and the repository's memory, and keeps the guardrails outside it.

