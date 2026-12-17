# Instructions for agents

This repository has an ek harness. Everything about how this software is made
lives in `.ek/`, next to the code. Read this file first, then `.ek/goal.md`.

## Before writing code

1. Read the spec (path in `.ek/ek.toml`) and `.ek/goal.md`.
2. Make sure the interview ran (`ek interview`): it compares the spec with
   `.ek/checklist.md` and opens questions for what is missing. If you find
   another unsettled item, open a question: `ek ask --from agent "<question>"`.
3. Do not ask about anything the spec already says. Unneeded questions cost
   human time, and human time is the main metric.
4. Do not guess an answer to an open question. Wait, or work on something the
   question does not block.

## How to work

- One task, one purpose, one small change. Small pull requests.
- Test first: write the failing test, then the code (TDD).
- Build only what a task needs now (YAGNI).
- Keep the fast checks green after every change: build, tests, lint.
- Record what you did in `.ek/journal/` (one line per change is enough).

## What you must not do

- Change `.ek/policy.toml`. Only a human changes the policy.
- Change your own instructions. Propose the change as a question instead.
- Change architecture, security or public interfaces without a human decision.
- Put secrets (API keys, passwords) anywhere in the repository.
