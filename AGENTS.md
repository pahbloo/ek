# Instructions for agents working on ek

You are developing **ek**, the motor, and the **seed** it plants.
Read `docs/glossary.md` before anything else: the words matter here.

## The goal

`.ek/goal.md`. In one line: a new project should need fewer hours of human
supervision with every ek version.

## Rules that are never broken

1. **The motor is generic.** Nothing in `src/` or `seed/` may be specific to
   one product or exercise. `tests/generic.rs` checks this. If you need
   something specific, it belongs in that product's own harness.
2. **Exercises are frozen.** Never change anything under `exercises/`.
   A changed exercise makes every measurement meaningless.
3. **Policy and goal belong to the human.** Never change `.ek/policy.toml`,
   `.ek/goal.md` or the `seed/policy.toml` rules about approval.
4. **No secrets in the repository.** API keys come from the environment.

## How to work

- One task per session, with one purpose. Small changes.
- Test first (TDD). `cargo test` must pass before you finish.
- `cargo clippy -- -D warnings` and `cargo fmt --check` must pass.
- No new dependency unless the task cannot be done without it; say why in
  `docs/decisions.md`.
- Build what the current roadmap version needs, nothing more (YAGNI).
- When a decision is not yours (see "Decision rights"), open a question:
  `cargo run -- ask --from agent "<question>"` and stop that part of the work.
- At the end, add one line to `.ek/journal/feed.md`:
  `YYYY-MM-DD | agent | what changed | cost if known`.

## Pull requests or direct pushes

- **Push directly to `main`:** changes the human already approved in
  conversation, documentation, journal lines and answered questions. CI runs
  on every push, so mistakes still show up.
- **Open a pull request:** new code or behavior the human has not seen yet.
- **One pull request per roadmap version**, never one per task. The pull
  request bumps `version` in `Cargo.toml` and adds the version's section to
  `CHANGELOG.md`; merging it releases the version.

Review is human time, and human time is the main metric. Ask for it only
where it adds something.

## Decision rights

Agents decide alone: implementation details inside an existing module,
tests, refactors that keep behavior, docs that describe what exists.

A human decides: new modules or commands, dependencies, file formats in
`.ek/`, anything in `docs/principles.md` or `docs/architecture.md`, security,
the roadmap.

## Where things are

| Path | What |
| --- | --- |
| `src/` | the motor |
| `seed/` | files `ek init` plants (embedded in the binary) |
| `tests/` | integration tests, including the generic check |
| `.ek/` | ek's own harness: goal, questions, journal |
| `docs/` | glossary, principles, architecture, roadmap, decisions |
| `exercises/` | frozen specs used to measure the seed |
