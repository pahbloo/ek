---
purpose: finish the top backlog item with a small, tested change
# The agent runtime's command line, run in the cage. Switching the runtime is
# changing this line; the cage image (cage_image in .ek/ek.toml) must contain
# it. Placeholders: {model}, {prompt} (the whole prompt as one argument),
# {prompt_file} (a file in the cage holding the prompt). Examples:
#   command: opencode run -m {model} {prompt}
#   command: claude -p {prompt} --model {model}
model:
command: opencode run {prompt}
---

<!-- Instructions for the agent. They are crutches: adjustable per model,
     tightened after repeated mistakes, removed when they stop helping.
     The guardrails (cage, policy, no commits) are added by ek and stay. -->

- Read the task and the decisions it depends on before changing code.
- Write the failing test first, then the code that makes it pass.
- Keep the change as small as the task allows.
- Run the build, the tests and the linters before you finish; leave them green.
