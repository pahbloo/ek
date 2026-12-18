//! ek: the motor.
//!
//! The motor is generic. It must never contain anything specific to one
//! product or exercise. `tests/generic.rs` enforces this.

mod backlog;
mod cage;
mod cost;
mod interview;
mod loops;
mod policy;
mod proxy;
mod questions;
mod seed;

use std::env;
use std::path::Path;
use std::process::ExitCode;

const HELP: &str = "\
ek - plants a self-improving harness in a repository

USAGE:
    ek init [--spec <path>]        Plant the seed in the current repository
    ek interview                   Ask only what the spec and answers leave open
                                   (needs EK_API_KEY and EK_MODEL; EK_API_BASE
                                   defaults to https://openrouter.ai/api/v1)
    ek cage -- <command> [args]    Run a command (e.g. a coding agent) in the cage:
                                   no network but ek's proxy, model calls through
                                   the proxy with the brake, key kept outside
    ek policy [approve]            Is .ek/policy.toml approved? 'approve' records
                                   its hash outside the repository; on any other
                                   change ek stops and opens a question
    ek backlog [add <title>]       List the backlog in order, or add an item
    ek loop work                   Run the work loop once: the top backlog item,
                                   an agent in the cage (.ek/loops/work.md), the
                                   result committed on a branch for review
    ek cost                        Spending today and this month against the caps
    ek ask [--from <name>] [--to <name>] <text>
                                   Open a question for a person or role
    ek questions [--all] [--to <name>]
                                   List open questions (--all includes answered)
    ek answer <id> [text]          Answer a question (reads a line if no text)
    ek version                     Print the version
    ek help                        Print this help
";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let root = Path::new(".");
    let result = match args.first().map(String::as_str) {
        Some("init") => seed::plant(root, flag_value(&args, "--spec").as_deref())
            .and_then(|()| policy::approve(root))
            .map(|_| println!("Policy approved: change .ek/policy.toml only with 'ek policy approve'.")),
        Some("policy") => match args.get(1).map(String::as_str) {
            None => policy::status(root),
            Some("approve") => policy::approve(root)
                .map(|h| println!("Policy approved ({}). Hash kept outside the repository.", &h[..12])),
            Some(other) => Err(format!("unknown 'ek policy {other}'. Use 'ek policy' or 'ek policy approve'.")),
        },
        Some("interview") => policy::check(root)
            .and_then(|_| interview::HttpModel::from_env())
            .and_then(|m| interview::run(root, &m))
            .map(|out| {
                match out.opened.len() {
                    0 => println!("Nothing new to ask: the spec, the answers and the open questions cover the checklist."),
                    n => println!(
                        "Opened {n} question(s): {}. See 'ek questions'.",
                        out.opened.join(", ")
                    ),
                }
                match out.cost {
                    Some(c) => println!("Cost: {c:.4} USD (recorded in .ek/ledger.csv)."),
                    None => println!("Cost unknown: set prices in .ek/ek.toml."),
                }
            }),
        Some("backlog") => match args.get(1).map(String::as_str) {
            None => backlog::list(root),
            Some("add") => backlog::add(root, &positional(&args[2..], &[]).join(" "))
                .map(|id| println!("Added backlog item {id}.")),
            Some(other) => Err(format!("unknown 'ek backlog {other}'. Use 'ek backlog' or 'ek backlog add <title>'.")),
        },
        Some("loop") => match args.get(1) {
            None => Err("usage: ek loop <name>   (e.g. ek loop work)".into()),
            Some(name) => policy::check(root)
                .and_then(|_| {
                    loops::work(
                        root,
                        name,
                        &mut |r, cmd| cage::run_cage(r, cmd),
                        &questions::now,
                    )
                })
                .map(|out| match out {
                    loops::Outcome::Idle => println!("Nothing to do: no 'todo' item in .ek/backlog/."),
                    loops::Outcome::Done { item, branch } => println!(
                        "Item {item} done on branch {branch}. Review it; merging it closes the item."
                    ),
                    loops::Outcome::Failed { item, branch, code } => println!(
                        "The agent failed (exit {code}) on item {item}. What it left is on branch {branch}; \
                         the item is still 'todo'. Delete or fix the branch before the next run."
                    ),
                }),
        },
        Some("cost") => cost::report(
            root,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0),
        ),
        Some("cage") => {
            let rest = &args[1..];
            let command = match rest.iter().position(|a| a == "--") {
                Some(i) => rest[i + 1..].to_vec(),
                None => rest.to_vec(),
            };
            match cage::run_cage(root, command) {
                Ok(code) => return ExitCode::from(code.clamp(0, 255) as u8),
                Err(e) => Err(e),
            }
        }
        // Runs inside the sidecar container; not meant to be typed by hand.
        Some("proxy") => proxy::Config::from_env().and_then(|c| {
            let port = env::var("EK_PROXY_PORT").unwrap_or_else(|_| "8080".into());
            proxy::serve(&format!("0.0.0.0:{port}"), c)
        }),
        Some("ask") => {
            let from = flag_value(&args, "--from").unwrap_or_else(|| "human".into());
            let to = flag_value(&args, "--to").unwrap_or_else(|| "human".into());
            let text = positional(&args[1..], &["--from", "--to"]).join(" ");
            questions::ask(root, &from, &to, &text).map(|id| println!("Opened question {id}."))
        }
        Some("questions") => questions::list(
            root,
            args.iter().any(|a| a == "--all"),
            flag_value(&args, "--to").as_deref(),
        ),
        Some("answer") => {
            let rest = positional(&args[1..], &[]);
            match rest.split_first() {
                Some((id, text)) => questions::answer(root, id, &text.join(" ")),
                None => Err("usage: ek answer <id> [text]".into()),
            }
        }
        Some("version") | Some("--version") | Some("-V") => {
            println!("ek {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Some("help") | Some("--help") | Some("-h") | None => {
            print!("{HELP}");
            Ok(())
        }
        Some(other) => Err(format!("unknown command '{other}'. Run 'ek help'.")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Value after a flag, e.g. `--spec path`.
fn flag_value(args: &[String], flag: &str) -> Option<String> {
    args.iter()
        .position(|a| a == flag)
        .and_then(|i| args.get(i + 1).cloned())
}

/// Arguments that are not flags nor values of the given value-taking flags.
fn positional(args: &[String], value_flags: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    let mut skip = false;
    for a in args {
        if skip {
            skip = false;
        } else if value_flags.contains(&a.as_str()) {
            skip = true;
        } else if !a.starts_with("--") {
            out.push(a.clone());
        }
    }
    out
}
