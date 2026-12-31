# Roadmap

Each version proves one thing. A version is done when its check passes.

| Version | Delivers | Done when |
| --- | --- | --- |
| **0.0.1** | `ek init` plants the seed; question queue as files (`ask`, `questions`, `answer`), each question with an assignee (a person or role) | the tests pass on Linux and Windows |
| **0.0.2** | Interview (`ek interview`): a model compares the spec with `.ek/checklist.md` and opens questions only for what is missing. Model API compatible with OpenRouter; key from the environment | On the frozen exercise, it asks every missing item and nothing the spec settles (see the exercise's private evaluation) |
| **0.0.3** | Cost ledger: every model call recorded in `.ek/ledger.csv`; cost cap brake | A run stops at the cap |
| **0.0.4** | Cage (`ek cage -- <command>`): agents run in a container; repository mounted; key stays outside through the model proxy | An agent in the cage cannot read the key or reach a host outside the policy |
| **0.0.5** | Policy hash kept outside the repository; loops stop on unapproved change | Editing `policy.toml` from the cage stops everything and opens a question |
| **0.0.6** | First work loop: takes the top item of the backlog (`.ek/backlog/`, ordered by the criteria the project chose in its interview) and runs an existing agent runtime in the cage with the task and the repository's memory. The runtime, its mode and the model are set per loop in `.ek/loops/` (for example DeepSeek Harness in PTC mode, OpenCode, Claude Code). Plus the journal feed | A small task goes from backlog to merged change, and switching the runtime is a one-line change in the loop's file |
| 0.0.6.1 | Estimation loop: predicts cost and time per backlog item; the supervisor compares predictions with the cost ledger and adjusts the estimator | Estimates for finished items are recorded next to real cost |
| **0.0.7** | The motor in Blood instead of Rust: same commands, same files, no new features | The tests of 0.0.6 pass in Blood, and both binaries behave the same on the same commands |
| 0.0.8 | Supervisor loop: rewrites other loops' instructions after failures. Instructions are split into **guardrails** (in the policy, out of every loop's reach) and **crutches** (marked adjustable, tuned to the model). The supervisor tightens crutches after repeated mistakes and loosens them when the model does not need them; a subtract loop proposes removing crutches that stopped helping | A repeated mistake leads to an instruction change that prevents it, and a crutch that adds cost without fewer mistakes is proposed for removal |
| 0.1.0 | First full round of an exercise, measured, plus two comparisons: the same model with a lean and a prescriptive seed, and the same model with two agent runtimes | Supervision hours, cost and milestones recorded for each round; the default runtime and seed style chosen from the results |

Until 0.0.8, the human is the supervisor.

### Agents and instructions

ek does not write its own agent loop. Context compaction, session history,
tool calling styles (such as programmatic tool calling) and other turn-by-turn
techniques belong to the agent runtime, which runs in the cage and is chosen
per loop. ek orchestrates loops, holds the guardrails and measures.

How much instruction helps depends on the model: research in 2026 (Microsoft's
Freehand and others) found heavy harnesses help weaker models and slow down
frontier ones, and not always in a simple line. So the seed does not assume
one level of guidance; the exercises measure it.

## After 0.1.0

Not started before the first exercise round is measured.

| Step | Delivers | Done when |
| --- | --- | --- |
| Seed variants | `seed/` becomes `seeds/default/`; `ek init --seed <name>` picks a variant. Each variant brings its own checklist and interview questions | Two variants plant and pass the generic check |
| Management seed | A variant for repositories that build a company management system: roles, work order types, external services, approval rules | Its interview covers those items on the second exercise |
| Second exercise | A frozen spec for a small consultancy's management system (clients, projects, work orders, outsourcing, team in and out) | First round measured, same metrics as the first exercise |
| Legacy exercise | A frozen open source project at a fixed version | First round measured |
| Shared library (maybe) | Concepts used by both ek and the systems it generates (questions with assignee, journal, brakes) extracted into a package | Only after both exist and the shared part is known |
