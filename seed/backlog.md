# Backlog

One file per work item: `NNNN-slug.md`. `ek backlog` lists them in order;
`ek backlog add <title>` adds one.

```
---
id: 0001
status: todo
rank: 10
---

# <title>

<What to do, and how we know it is done.>
```

- `status`: `todo`, `doing` or `done`.
- `rank`: lower comes first. Whoever orders the backlog sets it, following the
  prioritization the project chose (see `.ek/checklist.md`).

`ek loop work` takes the best ranked `todo` item, runs the agent in the cage
on a branch `ek/<id>-<slug>`, and commits the result there with the item
marked `done`. Merging the branch closes the item. While a branch waits for
review, the loop does not start another item.
