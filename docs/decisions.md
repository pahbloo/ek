# Decisions

Newest first. Each entry: date, decision, why.

- **2026-12-30 · Motor in Blood, no longer in Rust (0.0.7).** Decided by the
  human: ek is an experimental project, so it can live with an experimental
  language. [Blood](https://github.com/anomalyco/blood) is pre-alpha. What that
  brings:
  - **The API key travels through unaudited code.** Blood's `http` and `tls`
    packages and its cryptography are pre-alpha and nobody has audited them
    (the layer is called `tls.Unaudited`). `tests/tls/check.sh` checks that it
    refuses unknown authorities, other hosts' certificates and TLS 1.2; that is
    not an audit. Use a key with a low spending limit at the provider.
    `tls.openssl` would avoid this, but only on Linux.
  - A bug that traps (index out of bounds, overflow) ends the whole program,
    the proxy included. The cage then has no way out, so it fails closed.
  - ek no longer reads `HTTPS_PROXY` for its own calls, nor `SSL_CERT_FILE`:
    it uses the system's certificates.
  - Windows support in Blood is experimental.
- **2026-12-30 · One pinned Blood version.** `toolchain` in `package.blood`,
  which CI, the release and the `Dockerfile` read. Upgraded once per ek
  version, at the start, in its own commit; earlier only if a Blood fix
  unblocks something or the version takes more than a month. Approved by the
  human.
- **2026-12-30 · Dependencies: Blood's `http` and `tls`.** They replace ureq.
  JSON and SHA-256 come from Blood's standard library, so serde_json and ek's
  own SHA-256 are gone. The FIPS vectors stay as a test.
- **2026-12-30 · The end of `cargo install ek`.** crates.io only takes Rust
  crates; the versions there stay, and 0.0.6 is the last. ek comes as a binary
  in the GitHub release. The sidecar image is built from that binary, checked
  against the release's `SHA256SUMS.txt`, which also makes it quicker to build.

- **2026-12-18 · Work loop design (0.0.6).** Backlog items and loops are
  Markdown files with front matter, like questions. The order is a `rank`
  number, so the motor imposes no prioritization method. A loop's runtime is
  one `command:` line with placeholders. The work loop commits on a branch
  `ek/<id>-<slug>` with the item already `done`, so merging closes it; one
  branch waits for review at a time (backpressure). ek commits locally only:
  pushing and opening a pull request stay with the human for now. Approved by
  the human.

- **2026-12-18 · Approved policy hash (0.0.5).** `ek policy approve` stores
  the SHA-256 of `.ek/policy.toml` in ek's config directory on the host, one
  file per repository. `ek cage` and `ek interview` refuse to run on a
  mismatch and open one question for `human`; while the cage runs, the host
  checks every second and stops cage and proxy, and the proxy refuses every
  request on its own. `ek init` approves the planted policy; approving answers
  the open question. Line endings are normalized before hashing so CRLF
  checkouts match.
- **2026-12-18 · SHA-256 written in ek, no new dependency.** About 70 lines,
  tested against the FIPS 180-4 vectors. A non-cryptographic hash would let an
  agent craft a different policy with the same hash. Approved by the human.

- **2026-12-17 · ek uses existing agent runtimes; it does not build its own
  agent loop.** Context compaction, session history, programmatic tool calling
  and similar techniques live in runtimes such as DeepSeek Harness, OpenCode
  and Claude Code, which improve faster than ek could. Each loop names its
  runtime, mode and model; the exercises compare them. Memory about the
  project lives in the repository (instructions, decisions, answered
  questions, journal), so any runtime starts from it.
- **2026-12-17 · Instructions are guardrails or crutches.** Guardrails (cage,
  key outside, cost brake, policy, human decision rights, journal) stay for
  every model, and stronger models need them more. Crutches (step-by-step
  instructions, workflow rules, reminders) are marked adjustable and tuned per
  model, because heavy guidance helps weaker models and can hurt frontier
  ones (Microsoft Research, Freehand, December 2026). The supervisor and a
  subtract loop tune and remove crutches; the exercises measure the effect.
- **2026-12-17 · The cage runs any command.** `ek cage -- <command>` lets the
  human run their coding agent isolated now, before ek's own loops exist.
- **2026-12-17 · Network isolation by a sidecar proxy.** The cage joins only
  an internal network; the sidecar (`ek proxy`) is its one door: model calls
  with the key added, the cost brake, and HTTPS tunnels to allowed hosts.
  The key never enters the cage. If a runtime cannot make an internal
  network, ek refuses to open the cage.
- **2026-12-17 · Runtimes: wslc, then Podman, then Docker.** WSL containers are
  built into Windows 11 and support internal networks; Podman runs rootless on
  Linux; Docker covers the rest. `EK_RUNTIME` overrides.
- **2026-12-17 · The proxy keeps its own copy of policy and ledger.** The cage
  can write to the repository, so the brake must not trust it while it runs.
  Policy changes made from inside the cage still take effect at the next
  start; 0.0.5 closes that with the approved policy hash.
- **2026-12-17 · The sidecar image is built locally from the released crate.**
  No image registry to publish to or make public. Unreleased versions and CI
  use the repository's `Dockerfile` through `EK_PROXY_IMAGE`.
- **2026-12-17 · CI runs on every branch.** Agents see the results before
  asking for review.

- **2026-12-17 · Cost from prices in `ek.toml`, provider figure first.**
  DeepSeek reports tokens, not money, so `.ek/ek.toml` holds prices per
  million tokens; when a provider reports the cost (OpenRouter), that figure
  is used.
- **2026-12-17 · With no cost cap, only the interview may call a model.** The
  interview is what asks for the cap; everything else waits until it is set.
  With a cap set, prices are required, or the brake could not count.
- **2026-12-17 · Caps per UTC day and per UTC month.** Both optional; when both
  are set, both apply.

- **2026-12-17 · Releases follow the version in `Cargo.toml`.** A push to
  `main` that carries an untagged version builds binaries, tags, releases and
  publishes to crates.io. Merging a version's pull request is the approval.
  Why: agents can push commits but not tags, and the human should not have to
  click through a release by hand.

- **2026-12-17 · Pull requests only where review adds something.** Changes the
  human approved in conversation, docs and journal go straight to `main`; new
  code or behavior goes through one pull request per roadmap version. Review
  is human time, the main metric.

- **2026-12-17 · Checklist splits "where it runs" from "how it is started".**
  First interview check (deepseek-flash, litictactoe spec 0.1) scored 3 of 4
  with no penalties: it asked framework, data and prioritization, and missed
  hosting. The spec said "one container, started with one command", and the
  single checklist item mixed both ideas, so the model took it as settled.

- **2026-12-17 · Model API: OpenAI-compatible chat completions.** One format
  works with OpenRouter, DeepSeek and others; switching provider means changing
  `EK_API_BASE`, `EK_API_KEY` and `EK_MODEL`. Default base: OpenRouter.
- **2026-12-17 · Dependencies: ureq and serde_json.** Needed to call the model
  API in 0.0.2. ureq is small and blocking (no async runtime) and builds cleanly
  on Windows; reqwest was set aside as heavier.
- **2026-12-17 · Real interview checks run in GitHub Actions.** A manual
  workflow plants the seed in an empty folder with a frozen exercise spec and
  runs the interview with the `EK_API_KEY` secret. Scoring against the
  exercise's evaluation notes is manual for now.

- **2026-12-16 · License: MIT OR Apache-2.0.** Users pick either. Apache-2.0
  gives an explicit patent grant; MIT keeps compatibility with GPLv2. The
  common choice in the Rust ecosystem.

- **2026-12-16 · Prioritization is decided per project.** The seed does not
  impose a method (WSJF, value over effort, fixed order). The checklist has a
  prioritization item, so the interview asks who sets value, how items are
  ordered and how effort is estimated, unless the spec already says. Whatever
  the method, each backlog field has one owner: value belongs to a human,
  effort to the estimation loop. Effort is estimated in money and time, so it
  can be checked against the cost ledger.

- **2026-12-16 · Company management is a seed variant, not part of the motor.**
  ek will not manage a company directly. A future seed variant will help a
  repository build a management system (work orders, client projects,
  outsourcing, team changes) whose automations assign work to people.
  Why: company and people data (hiring, evaluations, clients) must not live in
  a git repository that every agent and collaborator can read; it belongs in
  the generated system's database, with access control per person. The
  repository keeps only the code and the rules of how the company works.
  Order: after 0.1.0, as the second exercise.
- **2026-12-16 · Questions have an assignee.** A question goes to a person or
  role, not always to "the human". Cheap now; it lets loops hand work to
  specific people later. Default assignee: `human`.

- **2026-12-16 · Name: ek.** Two letters, easy to type with both hands, free on
  the crates.io index on this date. Leaven/sourdough names were set aside:
  common among scaffolding projects.
- **2026-12-16 · Motor and seed get their own repository from the start.** The
  first product is given to it as an exercise, so the motor stays generic by
  structure, and the exercise can be repeated to measure each seed version.
- **2026-12-16 · Motor in Rust.** One binary, installable with cargo.
- **2026-12-16 · Zero dependencies in 0.0.1.** Nothing needed them yet.
- **2026-12-16 · Questions are Markdown files.** Any tool can read and answer
  them; the same file is shown in the terminal now and in the journal later.
- **2026-12-16 · Main metric: human supervision hours** a new project needs in
  its first weeks. It must drop with each ek version.
