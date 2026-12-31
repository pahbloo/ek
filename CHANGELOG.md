# Changelog

Each version's section becomes its GitHub release notes.

## 0.0.7

ek is now written in Blood (https://github.com/anomalyco/blood) instead of
Rust. The commands, the files in `.ek/`, the cage and the approved policies are
the same: a repository that works with 0.0.6 works with 0.0.7 as it is.

**Before you upgrade:** Blood is pre-alpha, and its TLS and cryptography have
not been audited. Your API key travels through them, so use a key with a low
spending limit at the provider.

- `cargo install ek` stops at 0.0.6. From now on, download the binary below.
  There is also one for Linux on arm64. macOS is Apple Silicon only, as before.
- The proxy image is built from the released binary, with its checksum
  verified, instead of being compiled on your machine.
- Model calls need a server with TLS 1.3. ek no longer uses `HTTPS_PROXY` or
  `SSL_CERT_FILE` for its own calls.
- When the agent could not be started, `ek loop work` says "ek could not run
  it" instead of "exit -1".
- The proxy refuses a request with an unreadable `Content-Length` instead of
  taking it as 0, and headers over 256 KiB.

## 0.0.6

The first work loop: a backlog item goes to a change waiting for review,
done by the agent runtime you choose, in the cage.

- The backlog: `.ek/backlog/NNNN-slug.md`, one file per item, with `status`
  (`todo`, `doing`, `done`) and `rank` (lower first; set by whoever orders the
  backlog, by the project's own criteria). `ek backlog` lists it in order and
  `ek backlog add <title>` adds an item.
- Loops: `.ek/loops/<name>.md`, with `purpose`, `model` and `command`, the
  agent runtime's command line (`{model}`, `{prompt}`, `{prompt_file}`), and
  the instructions as the body. Switching the runtime is changing one line.
- `ek loop work`: with a clean tree and no `ek/*` branch waiting for review,
  takes the best ranked `todo` item, creates `ek/<id>-<slug>`, runs the
  command in the cage with the instructions, the task and where the
  repository's memory is, then commits the result there with the item marked
  `done` and a line in `.ek/journal/feed.md` with the run's cost from the
  ledger. Merging the branch closes the item. If the agent fails, its work is
  committed as WIP on the branch and the item stays `todo`.
- The seed plants `.ek/loops/work.md` (OpenCode by default, with examples for
  other runtimes), `.ek/backlog/README.md` and `.ek/journal/feed.md`.

Upgrading: repositories planted before 0.0.6 need `.ek/loops/work.md`; copy
it from a fresh `ek init` in an empty folder.

Install: `cargo install ek`, or download a binary below.

## 0.0.5

The approved policy: an agent cannot loosen its own cage by editing
`.ek/policy.toml`.

- `ek policy approve` records the SHA-256 of `.ek/policy.toml` in ek's config
  directory on the host (`~/.config/ek/approved/`, on Windows
  `%APPDATA%\ek\approved\`; `EK_CONFIG_DIR` overrides), never in the
  repository and never mounted in the cage. `ek policy` shows whether the
  current policy is approved. `ek init` approves the policy it plants.
- `ek cage` and `ek interview` refuse to run when the policy differs from the
  approved one, and open a question for `human` (only one, however many times
  ek stops).
- While the cage runs, ek checks the policy every second; on a change it stops
  the cage and the proxy and opens the question. The proxy also refuses every
  model call and tunnel as soon as the policy differs.
- Approving the change answers the question.
- CI and `tests/cage/check.ps1` check that editing the policy from the cage
  stops it and opens a question.

Upgrading: repositories planted with an older ek have no approved policy yet.
Review `.ek/policy.toml` and run `ek policy approve` once.

Install: `cargo install ek`, or download a binary below.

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
