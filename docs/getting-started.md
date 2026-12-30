# Getting started

## 1. Get the code

```sh
git clone https://github.com/pahbloo/ek
cd ek
```

## 2. Install Blood

ek is written in [Blood](https://github.com/anomalyco/blood). `toolchain` in
`package.blood` names the exact version; install that one. Blood needs Clang 16
or newer.

Linux, WSL or macOS (Apple Silicon):

```sh
version=$(sed -n 's/^ *toolchain: "\(.*\)"/\1/p' package.blood)
curl -fsSLO "https://raw.githubusercontent.com/anomalyco/blood/v$version/tools/install/install.sh"
sh install.sh --version "$version"
export PATH="$HOME/.blood/bin:$PATH"
```

Windows (PowerShell). Blood's Windows support is experimental. It needs LLVM
and the Visual Studio Build Tools with "Desktop development with C++":

```powershell
winget install LLVM.LLVM
$version = [regex]::Match((Get-Content -Raw package.blood), 'toolchain: "(.*)"').Groups[1].Value
Invoke-WebRequest "https://raw.githubusercontent.com/anomalyco/blood/v$version/tools/install/install.ps1" -OutFile install.ps1
.\install.ps1 -Version $version
```

## 3. Build and test

```sh
blood check
blood lint
blood test
mkdir -p target && blood build -o target/ek
```

The binary is `target/ek` (`target\ek.exe` on Windows with `-o target\ek.exe`).
Copy it to a folder on your `PATH`. It runs on processors from about 2013 on;
for older ones set `BLOOD_CPU=generic` when building, as releases do.

CI runs these on Linux, Windows and macOS for every push and pull request. When
a push to `main` changes the version in `package.blood` to one that has no tag
yet, the Release workflow builds the binaries and creates the tag and the
GitHub release, with notes from the version's section in `CHANGELOG.md`.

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

## 5. Run an agent in the cage

`ek cage -- <command>` runs a command in a container that cannot see your API
key and cannot reach the internet except through ek. It needs WSL containers
(`wslc`, built into Windows 11 with `wsl --update`), Podman or Docker.

1. Set a cost cap in `.ek/policy.toml` and prices in `.ek/ek.toml`: the cage
   cannot call the model without them.
2. List the hosts the agent needs under `[network] allow` in
   `.ek/policy.toml`, e.g. `["index.crates.io", "static.crates.io"]` for
   Rust or `["registry.npmjs.org"]` for npm.
3. Set `cage_image` in `.ek/ek.toml` to an image that contains your agent.
4. Keep `EK_API_KEY` and `EK_API_BASE` in your environment, as for the
   interview. For agents that speak the Anthropic API (Claude Code), point
   `EK_API_BASE` at an Anthropic-compatible endpoint, such as
   `https://api.deepseek.com/anthropic`.
5. Run, for example, `ek cage -- opencode`.

To check the cage on your machine without spending anything, run
`tests/cage/check.sh <runtime>` (Linux, macOS) or `tests\cage\check.ps1`
(Windows PowerShell). It uses a fake key and checks that the key stays out of
the cage, allowed hosts work, other hosts and direct internet do not, and model
calls go through the proxy.

Inside the cage, `OPENAI_BASE_URL` and `ANTHROPIC_BASE_URL` point at the proxy
and the API keys are placeholders. The first run builds the proxy image from
the released Linux binary.

## 6. Answer ek's own open questions

ek develops itself with its own harness. Its first questions are waiting:

```sh
ek questions
```

Answer them with `ek answer <id>` or by editing the files in `.ek/questions/`.

## 7. Start an agent session

Use **Claude Code** in the repository folder. It reads `CLAUDE.md`, which
loads `AGENTS.md`. Any agent that reads `AGENTS.md` works the same way
(Codex CLI, OpenCode and others); point it at `AGENTS.md` if it does not.

Prefer running it in the cage (`ek cage -- <agent>`), so it cannot see your
key or reach the internet beyond the policy.

First prompt:

> Read AGENTS.md, docs/glossary.md and docs/roadmap.md. Plan the next version in
> docs/roadmap.md as a list of small tasks, each with its test. Do not write
> code yet. Open questions with `blood run -- ask --from agent` for every
> decision that AGENTS.md says belongs to a human, such as which
> dependency to use.

Then answer the questions, approve the plan, and give it one task per session.

## 8. You are the supervisor

Until the supervisor loop exists (0.0.8), you are it. After each session:

1. Read the diff and the journal line.
2. If the agent made a mistake that could repeat, change `AGENTS.md`, a test
   or a lint rule so it cannot happen again. Fixing the code alone is not enough.
3. Log your time: one line in `.ek/journal/feed.md` with `human | supervision | Nmin`.

Those minutes are the main metric. They are how we will know the seed improves.
