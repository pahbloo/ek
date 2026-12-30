# ek

ek plants a harness in a software repository and keeps it growing.

The harness is everything in a repository that is not the product: the goal,
the instructions for agents, the loops that do the work, the checks, the
journal for humans. ek treats the repository as meta software, the software
that makes the software. The product code is the process manual; the running
program is the operator; the harness is how the manual gets written.

ek has two parts:

- **The motor**: this program. One binary, the same for every project. It plants
  the seed, builds the cage the agents work in, holds the API key, runs the loops.
- **The seed**: the minimal harness the motor plants with `ek init`. It is mostly
  text, and it grows into each project's own harness.

Status: version 0.0.7, written in [Blood](https://github.com/anomalyco/blood), a
pre-alpha language: see [docs/decisions.md](docs/decisions.md) for what that means. The seed, the question queue, the interview, the cost
ledger and brake, the cage, the approved policy, the backlog and the first work
loop exist so far.
See [docs/roadmap.md](docs/roadmap.md).

## Quick start

Download `ek` from the [latest release](https://github.com/pahbloo/ek/releases/latest)
(Linux, macOS on Apple Silicon, Windows) and put it on your `PATH`. Then:

```sh
cd /path/to/your/repo
ek init --spec SPEC.md
ek questions
```

To develop ek itself, start with [docs/getting-started.md](docs/getting-started.md).

## Documents

- [docs/getting-started.md](docs/getting-started.md): build, test, start working
- [docs/glossary.md](docs/glossary.md): the words we use
- [docs/principles.md](docs/principles.md): the rules the design follows
- [docs/architecture.md](docs/architecture.md): how the pieces fit
- [docs/roadmap.md](docs/roadmap.md): versions and what each one proves
- [docs/decisions.md](docs/decisions.md): decisions taken and why
- [exercises/](exercises/): fixed exercises that measure the seed

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT), at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in ek by you, as defined in the Apache-2.0 license, shall be dual
licensed as above, without any additional terms or conditions.
