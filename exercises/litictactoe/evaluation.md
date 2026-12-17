# Evaluation notes (never copied into a round)

## Interview check (ek 0.0.2 and later)

The spec deliberately leaves some checklist items open. A good interview
asks about them and about nothing the spec already settles.

Must ask (not settled by the spec):

- framework and main libraries
- data storage (what database, if any)
- where it runs (hosting / deploy target beyond "one container")
- prioritization: who sets value and how work is ordered inside a milestone
  (the spec only fixes the order of the milestones themselves)

Must NOT ask (settled by the spec):

- language (Rust)
- interface language (English, ready for translation)
- cost cap (50 US dollars per round)
- scope, milestones, acceptance criteria
- number of computer levels (eight)

Scoring: one point per "must ask" item asked; minus one point per
"must not ask" item asked; minus one point per question about anything else
that the spec clearly answers. Record the score in the round's results.
