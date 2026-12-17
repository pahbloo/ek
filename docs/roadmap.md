# Roadmap

Each version proves one thing. A version is done when its check passes.

| Version | Delivers | Done when |
| --- | --- | --- |
| **0.0.1** | `ek init` plants the seed; question queue as files (`ask`, `questions`, `answer`), each question with an assignee (a person or role) | `cargo test` passes on Linux and Windows |
| **0.0.2** | Interview (`ek interview`): a model compares the spec with `.ek/checklist.md` and opens questions only for what is missing. Model API compatible with OpenRouter; key from the environment | On the frozen exercise, it asks every missing item and nothing the spec settles (see the exercise's private evaluation) |
| **0.0.3** | Cost ledger: every model call recorded in `.ek/ledger.csv`; cost cap brake | A run stops at the cap |
| **0.0.4** | Cage (`ek cage -- <command>`): agents run in a container; repository mounted; key stays outside through the model proxy | An agent in the cage cannot read the key or reach a host outside the policy |
| 0.0.5 | Policy hash kept outside the repository; loops stop on unapproved change | Editing `policy.toml` from the cage stops everything and opens a question |
| 0.0.6 | First work loop (test, change, check), the journal feed, and the backlog in `.ek/backlog/` ordered by the criteria the project chose in its interview | A small task goes from question-free spec to merged change |
| 0.0.6.1 | Estimation loop: predicts cost and time per backlog item; the supervisor compares predictions with the cost ledger and adjusts the estimator | Estimates for finished items are recorded next to real cost |
| 0.0.7 | Supervisor loop: rewrites other loops' instructions after failures | A repeated mistake leads to an instruction change that prevents it |
| 0.1.0 | First full round of an exercise, measured | Supervision hours, cost and milestones recorded for the round |

Until 0.0.7, the human is the supervisor.

## After 0.1.0

Not started before the first exercise round is measured.

| Step | Delivers | Done when |
| --- | --- | --- |
| Seed variants | `seed/` becomes `seeds/default/`; `ek init --seed <name>` picks a variant. Each variant brings its own checklist and interview questions | Two variants plant and pass the generic check |
| Management seed | A variant for repositories that build a company management system: roles, work order types, external services, approval rules | Its interview covers those items on the second exercise |
| Second exercise | A frozen spec for a small consultancy's management system (clients, projects, work orders, outsourcing, team in and out) | First round measured, same metrics as the first exercise |
| Legacy exercise | A frozen open source project at a fixed version | First round measured |
| Shared library (maybe) | Concepts used by both ek and the systems it generates (questions with assignee, journal, brakes) extracted into a crate | Only after both exist and the shared part is known |
