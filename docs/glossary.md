# Glossary

| Term | Meaning |
| --- | --- |
| **Product** | The software being built, e.g. a web game. Its code is the process manual; the running program is the operator. |
| **Harness** | Everything in a product repository that is not the product: goal, instructions, loop definitions, checks, policy, journal. Lives in `.ek/` and `AGENTS.md`. |
| **Motor** | The `ek` executable. Generic, the same for every project, developed in this repository. Runs outside the cage. Plants the seed, builds the cage, holds the API key and the policy hash, runs the loops. |
| **Seed** | The minimal harness the motor plants with `ek init`. Mostly text. Grows into a project's own harness. |
| **Cage** | The container where agents work (`ek cage -- <command>`). Sees the repository and an internal network whose only door is the sidecar. |
| **Sidecar** | The container that runs `ek proxy` next to the cage: holds the key, forwards model calls with the brake, tunnels to allowed hosts. |
| **Agent** | One run of a model doing one task. |
| **Agent runtime** | The program that runs an agent's turn-by-turn loop (tools, context, history), such as DeepSeek Harness, OpenCode or Claude Code. Runs in the cage; chosen per loop. ek does not build one. |
| **Guardrail** | An instruction or limit that stays whatever the model: cage, key outside, cost brake, policy, human decision rights. Lives out of the loops' reach. |
| **Crutch** | An instruction that helps a model work (steps, workflow rules, reminders). Adjustable per model; the supervisor tightens or loosens it, and the subtract loop removes it when it stops helping. |
| **Loop** | A process with a single, measurable purpose that runs agents again and again. Example: a bug loop, a docs loop. Always one loop per purpose. |
| **Supervisor** | A loop that rewrites the instructions of other loops. A loop never rewrites its own instructions. At first, the supervisor is the human. |
| **Policy** | The cage rules: network, mounts, cost cap, what needs approval. Lives in `.ek/policy.toml`; only a human changes it; its approved hash is kept outside the repository. |
| **Ledger** | `.ek/ledger.csv`: one line per model call with tokens and cost. The brakes read it. |
| **Brakes** | Automatic stop triggers (cost cap, open PR limit, merge conflicts) plus the manual stop. |
| **Question** | A decision or piece of work a loop needs from a person, kept as a file in `.ek/questions/`. Has an assignee: a person or a role. |
| **Backlog** | Work items in `.ek/backlog/`, one file each, ordered by the criteria the project chose. Value is set by a human (the PO), effort by the estimation loop. `rank` sets the order. |
| **Seed variant** | A seed for a kind of project (default, legacy, management system), with its own checklist and interview. Planned after 0.1.0. |
| **Interview** | The seed's first job: compare the spec with the checklist and ask only what is missing. |
| **Journal** | What humans read: a live feed, a daily summary, a weekly article, plus decisions waiting for them. |
| **Spec** | The document describing a product. For an exercise, frozen and versioned. |
| **Exercise** | A frozen spec used to measure a seed version. Each round starts from an empty repository. |
| **Round** | One run of an exercise: empty repo + seed + spec, until all milestones pass or the cost cap is hit. |
| **Supervision hours** | Human hours spent on a round. The main metric of the seed. |

## Measures

- **Effectiveness**: is the software doing its job for its users?
- **Efficacy**: did a change do what it promised? Tests pass, bugs stay fixed.
- **Efficiency**: cost and time per change. Never optimized alone.
