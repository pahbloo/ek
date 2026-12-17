# Getting started

## 1. Install Rust

Windows (PowerShell):

```powershell
winget install Rustlang.Rustup
rustup default stable
```

Rust on Windows needs the Visual Studio C++ Build Tools. If `cargo build`
complains about `link.exe`, install "Desktop development with C++" from the
Visual Studio Installer.

Linux or WSL:

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

ek needs Rust 1.85 or newer (edition 2024).

## 2. Get the code

```sh
git clone https://github.com/pahbloo/ek
cd ek
```

Or install the latest version directly: `cargo install --git https://github.com/pahbloo/ek`.

CI runs `fmt`, `clippy` and the tests on Linux, Windows and macOS for every
push and pull request. When a push to `main` changes the version in
`Cargo.toml` to one that has no tag yet, the Release workflow builds the
binaries, creates the tag and the GitHub release (notes from the version's
section in `CHANGELOG.md`) and publishes to crates.io.

## 3. Build and test

```sh
cargo build --release
cargo test
```

The binary is `target/release/ek` (`ek.exe` on Windows). To install it on
your PATH: `cargo install --path .`

Try it in a scratch folder:

```sh
mkdir scratch && cd scratch
cp ../exercises/litictactoe/spec.md SPEC.md
ek init --spec SPEC.md
ek ask "What is the deploy target?"
ek questions
ek answer 1 "A single VPS with Podman"
ek questions --all
```

## 4. Run the interview

`ek interview` calls a model through any OpenAI-compatible API. Set:

| Variable | Example |
| --- | --- |
| `EK_API_KEY` | your provider's key (never commit it) |
| `EK_MODEL` | `deepseek-flash` (DeepSeek) or a provider's model id |
| `EK_API_BASE` | `https://api.deepseek.com` for DeepSeek; defaults to OpenRouter |

Costs go to `.ek/ledger.csv`; `ek cost` shows them against the caps in
`.ek/policy.toml`. For providers that report tokens but not money (DeepSeek),
put their prices per million tokens in `.ek/ek.toml` as
`price_input_per_mtok` and `price_output_per_mtok`. Until a cap is set, only
`ek interview` may call a model.

To check it on the frozen exercise without your computer: add the
`EK_API_KEY` repository secret, then Actions > Interview check > Run workflow.
The run summary lists the questions; score them with
`exercises/litictactoe/evaluation.md`.

## 5. Answer ek's own open questions

ek develops itself with its own harness. Its first questions are waiting:

```sh
ek questions
```

Answer them with `ek answer <id>` or by editing the files in `.ek/questions/`.

## 6. Start an agent session

Use **Claude Code** in the repository folder. It reads `CLAUDE.md`, which
loads `AGENTS.md`. Any agent that reads `AGENTS.md` works the same way
(Codex CLI, OpenCode and others); point it at `AGENTS.md` if it does not.

Run it on your machine for now, with you watching. The cage arrives in 0.0.4;
until then, do not run agents unattended.

First prompt:

> Read AGENTS.md, docs/glossary.md and docs/roadmap.md. Plan the next version in
> docs/roadmap.md as a list of small tasks, each with its test. Do not write
> code yet. Open questions with `cargo run -- ask --from agent` for every
> decision that AGENTS.md says belongs to a human, such as which HTTP client
> dependency to use.

Then answer the questions, approve the plan, and give it one task per session.

## 7. You are the supervisor

Until the supervisor loop exists (0.0.7), you are it. After each session:

1. Read the diff and the journal line.
2. If the agent made a mistake that could repeat, change `AGENTS.md`, a test
   or a lint rule so it cannot happen again. Fixing the code alone is not enough.
3. Log your time: one line in `.ek/journal/feed.md` with `human | supervision | Nmin`.

Those minutes are the main metric. They are how we will know the seed improves.
