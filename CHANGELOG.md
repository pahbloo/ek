# Changelog

Each version's section becomes its GitHub release notes.

## 0.0.4

The cage: run a coding agent where it cannot see your key or reach the
internet, except through ek.

- `ek cage -- <command>` runs any command, usually an agent such as OpenCode
  or Claude Code, in a container with the repository mounted at `/work`.
- The container sits on an internal network with no route out. Its only door
  is a sidecar running `ek proxy`, which:
  - forwards model calls (`$OPENAI_BASE_URL`, `$ANTHROPIC_BASE_URL` in the
    cage) to the real API with the real key, which stays in the sidecar;
  - applies the cost brake and records every call in the ledger, including
    streamed responses;
  - opens HTTPS tunnels only to hosts listed in `[network] allow` of
    `.ek/policy.toml`.
- The proxy decides from its own copy of the policy and ledger, kept in a
  volume the cage cannot see, so an agent cannot lift the brake by editing
  files in the repository.
- Runtimes: WSL containers (`wslc`), then Podman, then Docker, whichever is
  installed first. If the runtime cannot create an internal network, ek
  refuses to open the cage.
- The cage image comes from `cage_image` in `.ek/ek.toml`.
- CI opens the cage with Docker and Podman and checks that the key is not
  visible, allowed hosts work, other hosts and direct internet do not, and the
  model path goes through the proxy.

Install: `cargo install ek`, or download a binary below.

## 0.0.3

Cost ledger and brake: ek knows what it spends and stops at the cap.

- Every model call is recorded in `.ek/ledger.csv`: time, purpose, model,
  input and output tokens, cost in US dollars.
- Cost comes from the provider when it reports it (OpenRouter), otherwise from
  prices per million tokens in `.ek/ek.toml` (`price_input_per_mtok`,
  `price_output_per_mtok`).
- The brake checks `cap_per_day` and `cap_per_month` in `.ek/policy.toml`
  (UTC days and months) before every call. With no cap set, only the
  interview may call a model, since the interview is what asks for the cap.
  With a cap set, prices are required.
- `ek cost` shows spending today and this month against the caps.
- Fix: running `ek interview` again no longer repeats questions it already
  opened.

Install: `cargo install ek`, or download a binary below.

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
