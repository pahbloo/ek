# Changelog

Each version's section becomes its GitHub release notes.

## 0.0.2

The interview: ek now asks only what the spec and the answers leave open.

- `ek interview` compares the spec (path in `.ek/ek.toml`) with
  `.ek/checklist.md` and the questions already asked, and opens questions
  only for checklist items that are still open.
- Works with any OpenAI-compatible API: set `EK_API_KEY`, `EK_MODEL` and
  `EK_API_BASE` (DeepSeek: `https://api.deepseek.com`, model `deepseek-flash`).
- The seed checklist asks about hosting separately from how the software is
  started and deployed, and about prioritization.
- A manual GitHub Actions workflow, "Interview check", runs the interview on a
  frozen exercise. On litictactoe it scored 4 of 4 with `deepseek-flash`.
- New dependencies: `ureq` and `serde_json`.

Install: `cargo install ek`, or download a binary below.

## 0.0.1

First release: `ek init` plants the seed; a question queue kept as Markdown
files (`ek ask`, `ek questions`, `ek answer`), each question with an assignee.
