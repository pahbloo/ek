# Instructions for agents working on ek

You are developing **ek**, the motor, and the **seed** it plants.
Read `docs/glossary.md` before anything else: the words matter here.

## The goal

`.ek/goal.md`. In one line: a new project should need fewer hours of human
supervision with every ek version.

## Rules that are never broken

1. **The motor is generic.** Nothing in `src/` or `seed/` may be specific to
   one product or exercise. `src/seed_tests.blood` checks this. If you need
   something specific, it belongs in that product's own harness.
2. **Exercises are frozen.** Never change anything under `exercises/`.
   A changed exercise makes every measurement meaningless.
3. **Policy and goal belong to the human.** Never change `.ek/policy.toml`,
   `.ek/goal.md` or the `seed/policy.toml` rules about approval.
4. **No secrets in the repository.** API keys come from the environment.

## How to work

- One task per session, with one purpose. Small changes.
- ek is written in [Blood](https://github.com/anomalyco/blood). Read its skill,
  `~/.blood/default/share/skill/SKILL.md`, before writing any.
- Test first (TDD). `blood test` must pass before you finish.
- `blood check` and `blood lint` must pass (lint advice is fine, warnings are not).
- After changing `seed/`, run `blood run ek.embed.main`.
- No new dependency unless the task cannot be done without it; say why in
  `docs/decisions.md`.
- `toolchain` in `package.blood` pins the Blood version, for CI too. Upgrade it
  once per ek version, at the start, in a commit of its own. Earlier only if a
  Blood fix unblocks the work, or if the version takes more than a month.
- Build what the current roadmap version needs, nothing more (YAGNI).
- When a decision is not yours (see "Decision rights"), open a question:
  `blood run -- ask --from agent "<question>"` and stop that part of the work.
- At the end, add one line to `.ek/journal/feed.md`:
  `YYYY-MM-DD | agent | what changed | cost if known`.

## Pull requests or direct pushes

- **Push directly to `main`:** changes the human already approved in
  conversation, documentation, journal lines and answered questions. CI runs
  on every push, so mistakes still show up.
- **Open a pull request:** new code or behavior the human has not seen yet.
- **One pull request per roadmap version**, never one per task. The pull
  request bumps `version` in `package.blood` and `src/version.blood`, and adds the version's section to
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
| `src/` | the motor, with its tests in `*_tests.blood` |
| `seed/` | files `ek init` plants (embedded in the binary) |
| `tests/` | checks against real things: a container runtime, TLS servers |
| `.ek/` | ek's own harness: goal, questions, journal |
| `docs/` | glossary, principles, architecture, roadmap, decisions |
| `exercises/` | frozen specs used to measure the seed |
