# Principles

ek's design follows Jonathan Nen's
[Principles of Loop Engineering](https://jonathannen.com/principles-of-loop-engineering/)
and the practices of Extreme Programming.

## Loop engineering

1. **Know what you iterate towards.** Every loop has a measurable goal.
2. **Tolerate a level of regression**, measure it, and be able to revert.
3. **Backpressure.** A loop pauses when its queue of open work is full.
4. **Avoid cycles.** One owner per output, so loops do not undo each other.
5. **Close the loop.** Measure how shipped changes land.
6. **One purpose per loop.** No mega loops.
7. **The codebase is the harness.** The harness lives in the repository, so
   fixes to it compound.
8. **A loop must be able to subtract.** Some loop removes code, cruft and
   harness rules that stopped helping.
9. **Short feedback.** The later the measure, the more there is to revert.
10. **No loop rewrites its own instructions.** A supervisor loop does.
11. **Stop triggers and a kill switch.**

## From Extreme Programming

- Test first: the test is the measurable goal of a change.
- Pair review: the reviewing agent did not write the change, ideally on a
  different model.
- Small releases: small pull requests.
- Continuous refactoring: a loop of its own.
- YAGNI: agents love to build what nobody asked for.

## ek's own

- **Everything in the repository.** Goal, milestones, bugs, decisions,
  documentation. External systems (a customer bug form) are only doors; a
  loop brings what comes in through them into the repository.
- **Questions are files.** Any tool can read and answer them.
- **Ask what is missing, and only that.** Unneeded questions are a cost.
- **Data about people stays out of the repository.** The repository holds code
  and rules; personal and client data lives in the systems it builds, behind
  access control.
- **Guardrails stay, crutches are tuned.** Limits that protect (cage, key,
  brake, policy, human decisions) apply to every model. Guidance that helps a
  model work is adjusted to the model and removed when it stops helping.
- **Use agent runtimes, do not rebuild them.** The turn-by-turn loop belongs to
  the runtime in the cage; ek orchestrates, guards and measures.
- **The human decides** architecture, security, interfaces, policy and goal.
- **Measure from day one**: effectiveness, efficacy, efficiency.
- **Grow by triggers.** Write growth rules as conditions ("when three similar
  bugs appear, propose a lint rule"), never as "eventually".
- **The seed learns from every project**, but only a human sends a lesson
  back to the seed.
