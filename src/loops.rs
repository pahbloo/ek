//! Loops: `.ek/loops/<name>.md`, one file per loop.
//!
//! ```text
//! ---
//! purpose: <one measurable purpose>
//! model: <model name passed to the runtime>
//! command: opencode run -m {model} {prompt}
//! ---
//!
//! <instructions for the agent: crutches, adjustable per model>
//! ```
//!
//! `command` is the agent runtime's command line, run in the cage. Changing
//! the runtime is changing that line. Placeholders: `{model}`, `{prompt}`
//! (the whole prompt as one argument) and `{prompt_file}` (a file in the
//! cage that holds the prompt).
//!
//! `ek loop work` is the first loop: it takes the top item of the backlog,
//! runs the agent on a branch of its own, and commits the result there with
//! the item marked done, so merging the branch closes the item.

use crate::backlog::{self, Item};
use crate::cost;
use std::fs;
use std::path::Path;
use std::process::Command;

/// Where the prompt is written while the agent runs. Removed before commit.
const PROMPT_FILE: &str = ".ek/run/prompt.md";
/// The repository is mounted here in the cage.
const CAGE_ROOT: &str = "/work";

#[derive(Debug, Clone, PartialEq)]
pub struct Loop {
    pub name: String,
    pub purpose: String,
    pub model: String,
    pub command: String,
    pub instructions: String,
}

/// Text after the front matter (`---` ... `---`).
fn body(content: &str) -> &str {
    let rest = content.trim_start();
    match rest.strip_prefix("---") {
        Some(after) => match after.find("\n---") {
            Some(end) => after[end + 4..].trim(),
            None => rest.trim(),
        },
        None => rest.trim(),
    }
}

/// Front matter value; empty when missing.
fn meta(content: &str, key: &str) -> String {
    let rest = content.trim_start();
    let Some(after) = rest.strip_prefix("---") else {
        return String::new();
    };
    let head = &after[..after.find("\n---").unwrap_or(after.len())];
    crate::questions::field(head, key).to_string()
}

impl Loop {
    pub fn load(root: &Path, name: &str) -> Result<Self, String> {
        let path = root.join(".ek/loops").join(format!("{name}.md"));
        let content = fs::read_to_string(&path).map_err(|e| {
            format!(
                "{}: {e}. A loop is defined in .ek/loops/<name>.md",
                path.display()
            )
        })?;
        let l = Loop {
            name: name.to_string(),
            purpose: meta(&content, "purpose"),
            model: meta(&content, "model"),
            command: meta(&content, "command"),
            instructions: body(&content).to_string(),
        };
        if l.command.is_empty() {
            return Err(format!(
                "{}: set 'command:' to the agent runtime's command line",
                path.display()
            ));
        }
        Ok(l)
    }
}

/// Splits a command line on spaces (double quotes group words) and fills
/// the placeholders.
pub fn command_line(template: &str, model: &str, prompt: &str) -> Result<Vec<String>, String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut quoted = false;
    let mut started = false;
    for c in template.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                started = true;
            }
            c if c.is_whitespace() && !quoted => {
                if started {
                    words.push(std::mem::take(&mut word));
                    started = false;
                }
            }
            c => {
                word.push(c);
                started = true;
            }
        }
    }
    if quoted {
        return Err(format!("unbalanced quotes in command: {template}"));
    }
    if started {
        words.push(word);
    }
    if template.contains("{model}") && model.is_empty() {
        return Err("the command uses {model} but the loop sets no 'model:'".into());
    }
    let file = format!("{CAGE_ROOT}/{PROMPT_FILE}");
    Ok(words
        .into_iter()
        .map(|w| {
            w.replace("{model}", model)
                .replace("{prompt_file}", &file)
                .replace("{prompt}", prompt)
        })
        .collect())
}

/// What the agent reads: the loop's instructions, the task, and where the
/// repository's memory is. The last part is a guardrail and stays fixed.
pub fn prompt(l: &Loop, item: &Item, task: &str) -> String {
    format!(
        "{instructions}\n\n# Your task (backlog item {id})\n\n{task}\n\n\
         # Memory\n\n\
         Before you start, read AGENTS.md and .ek/goal.md, and the answered \
         questions in .ek/questions/: they hold the decisions already taken. \
         .ek/journal/feed.md says what happened recently.\n\n\
         # Rules from ek\n\n\
         - Work only on this task.\n\
         - Do not commit and do not switch branches: ek commits your work on \
         its own branch when you finish, for a human to review.\n\
         - Do not change .ek/policy.toml: ek stops everything if it changes.\n\
         - If a decision is not yours, open a question with \
         `ek ask --from agent \"<question>\"` and stop.\n",
        instructions = l.instructions.trim(),
        id = item.id,
        task = task.trim(),
    )
}

fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .map_err(|e| format!("git: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        Err(format!(
            "git {}: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

/// Runs a command in the cage and returns its exit code.
pub type Runner<'a> = dyn FnMut(&Path, Vec<String>) -> Result<i32, String> + 'a;

/// What a work loop run did.
#[derive(Debug, PartialEq)]
pub enum Outcome {
    /// Nothing `todo` in the backlog.
    Idle,
    /// The agent finished; the change waits on `branch` for review.
    Done { item: String, branch: String },
    /// The agent failed; what it left is on `branch`, item back to `todo`.
    Failed {
        item: String,
        branch: String,
        code: i32,
    },
}

/// Runs the work loop once. `run` executes a command in the cage and
/// returns its exit code.
pub fn work(
    root: &Path,
    name: &str,
    run: &mut Runner,
    now: &dyn Fn() -> u64,
) -> Result<Outcome, String> {
    let l = Loop::load(root, name)?;
    if !git(root, &["status", "--porcelain"])?.is_empty() {
        return Err("the working tree has uncommitted changes: commit or stash them first".into());
    }
    // Backpressure: one change waiting for review at a time.
    let waiting = git(root, &["branch", "--no-merged", "HEAD", "--list", "ek/*"])?;
    if let Some(b) = waiting.lines().next() {
        return Err(format!(
            "branch {} is waiting for review: merge it or delete it first",
            b.trim_start_matches(['*', '+', ' '])
        ));
    }
    let Some(item) = backlog::next(root)? else {
        return Ok(Outcome::Idle);
    };
    let base = git(root, &["rev-parse", "--abbrev-ref", "HEAD"])?;
    let branch = item.branch();
    git(root, &["checkout", "-q", "-b", &branch])?;

    let content = fs::read_to_string(&item.path).map_err(|e| e.to_string())?;
    let text = prompt(&l, &item, body(&content));
    let prompt_path = root.join(PROMPT_FILE);
    if let Some(d) = prompt_path.parent() {
        fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    fs::write(&prompt_path, &text).map_err(|e| e.to_string())?;
    backlog::set_status(&item, "doing")?;

    let started = now();
    let line = command_line(&l.command, &l.model, &text)?;
    let code = run(root, line).unwrap_or_else(|e| {
        eprintln!("error: {e}");
        -1
    });
    let _ = fs::remove_dir_all(root.join(".ek/run"));

    let (spent, unknown) = cost::since(root, started);
    let cost = if unknown > 0 {
        format!("{spent:.4} USD + {unknown} call(s) of unknown cost")
    } else {
        format!("{spent:.4} USD")
    };
    let ok = code == 0;
    backlog::set_status(&item, if ok { "done" } else { "todo" })?;
    let what = if ok {
        format!("{} (backlog {})", item.title, item.id)
    } else {
        format!("FAILED (exit {code}): {} (backlog {})", item.title, item.id)
    };
    let feed = root.join(".ek/journal/feed.md");
    let model = if l.model.is_empty() {
        String::new()
    } else {
        format!(", {}", l.model)
    };
    let entry = format!(
        "{} | loop {}{model} | {what} | {cost}\n",
        cost::date(now()),
        l.name
    );
    let mut journal = fs::read_to_string(&feed).unwrap_or_default();
    if !journal.is_empty() && !journal.ends_with('\n') {
        journal.push('\n');
    }
    journal.push_str(&entry);
    fs::write(&feed, journal).map_err(|e| format!("{}: {e}", feed.display()))?;

    git(root, &["add", "-A"])?;
    let message = if ok {
        format!(
            "{}\n\nek loop {}: backlog item {}.",
            item.title, l.name, item.id
        )
    } else {
        format!(
            "WIP (failed): {}\n\nek loop {}: backlog item {}, agent exited with {code}.",
            item.title, l.name, item.id
        )
    };
    git(root, &["commit", "-q", "-m", &message])?;
    git(root, &["checkout", "-q", &base])?;
    Ok(if ok {
        Outcome::Done {
            item: item.id,
            branch,
        }
    } else {
        Outcome::Failed {
            item: item.id,
            branch,
            code,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOOP: &str = "---\npurpose: finish backlog items\nmodel: m1\n\
                        command: agent run -m {model} \"{prompt}\"\n---\n\nBe brief.\n";

    fn repo(name: &str) -> std::path::PathBuf {
        let d = crate::questions::tests::temp_dir(name);
        fs::create_dir_all(d.join(".ek/loops")).unwrap();
        fs::create_dir_all(d.join(".ek/journal")).unwrap();
        fs::write(d.join(".ek/loops/work.md"), LOOP).unwrap();
        fs::write(d.join(".ek/journal/feed.md"), "# Feed\n").unwrap();
        for args in [
            &["init", "-q", "-b", "main"][..],
            &["config", "user.name", "test"],
            &["config", "user.email", "test@example.invalid"],
            &["config", "commit.gpgsign", "false"],
        ] {
            git(&d, args).unwrap();
        }
        backlog::add(&d, "Add a greeting").unwrap();
        git(&d, &["add", "-A"]).unwrap();
        git(&d, &["commit", "-q", "-m", "start"]).unwrap();
        d
    }

    #[test]
    fn the_planted_work_loop_loads() {
        let d = crate::questions::tests::temp_dir("loop-seed");
        crate::seed::plant(&d, None).unwrap();
        let l = Loop::load(&d, "work").unwrap();
        assert_eq!(l.command, "opencode run {prompt}");
        assert!(l.instructions.contains("failing test"));
        assert!(command_line(&l.command, &l.model, "go").is_ok());
    }

    #[test]
    fn reads_the_loop_file() {
        let d = repo("loop-read");
        let l = Loop::load(&d, "work").unwrap();
        assert_eq!(l.model, "m1");
        assert_eq!(l.purpose, "finish backlog items");
        assert_eq!(l.instructions, "Be brief.");
        assert!(Loop::load(&d, "nope").is_err());
    }

    #[test]
    fn command_line_fills_placeholders() {
        let line = command_line("agent run -m {model} \"{prompt}\"", "m1", "do it now").unwrap();
        assert_eq!(line, ["agent", "run", "-m", "m1", "do it now"]);
        let file = command_line("claude -p --file {prompt_file}", "", "x").unwrap();
        assert_eq!(file[3], "/work/.ek/run/prompt.md");
        assert!(command_line("a {model}", "", "x").is_err());
        assert!(command_line("a \"b", "m", "x").is_err());
    }

    #[test]
    fn a_task_goes_from_backlog_to_a_branch_with_the_item_done() {
        let d = repo("loop-work");
        let mut seen = Vec::new();
        let mut run = |root: &Path, cmd: Vec<String>| {
            assert!(root.join(PROMPT_FILE).is_file());
            fs::write(root.join("hello.txt"), "hello\n").unwrap();
            seen = cmd;
            Ok(0)
        };
        let out = work(&d, "work", &mut run, &|| 1_797_634_924).unwrap();
        let branch = "ek/0001-add-a-greeting".to_string();
        assert_eq!(
            out,
            Outcome::Done {
                item: "0001".into(),
                branch: branch.clone()
            }
        );
        assert_eq!(seen[..4], ["agent", "run", "-m", "m1"]);
        assert!(seen[4].starts_with("Be brief."));
        assert!(seen[4].contains("Add a greeting"));
        // Back on main, untouched; the change waits on the branch.
        assert_eq!(
            git(&d, &["rev-parse", "--abbrev-ref", "HEAD"]).unwrap(),
            "main"
        );
        assert!(!d.join("hello.txt").exists());
        let files = git(&d, &["show", "--name-only", "--format=", &branch]).unwrap();
        assert!(files.contains("hello.txt"));
        assert!(!files.contains("prompt.md"));
        let item = git(
            &d,
            &[
                "show",
                &format!("{branch}:.ek/backlog/0001-add-a-greeting.md"),
            ],
        )
        .unwrap();
        assert!(item.contains("status: done"));
        let feed = git(&d, &["show", &format!("{branch}:.ek/journal/feed.md")]).unwrap();
        assert!(
            feed.contains(
                "2026-12-18 | loop work, m1 | Add a greeting (backlog 0001) | 0.0000 USD"
            )
        );

        // Backpressure: the next run waits until the branch is merged.
        backlog::add(&d, "Second").unwrap();
        git(&d, &["add", "-A"]).unwrap();
        git(&d, &["commit", "-q", "-m", "second item"]).unwrap();
        let err = work(&d, "work", &mut |_, _| Ok(0), &|| 0).unwrap_err();
        assert!(err.contains("waiting for review"), "{err}");
        // Merging the branch closes the item; the next run takes the next one.
        git(&d, &["merge", "-q", "--no-edit", &branch]).unwrap();
        let next = work(&d, "work", &mut |_, _| Ok(0), &|| 0).unwrap();
        assert!(matches!(next, Outcome::Done { item, .. } if item == "0002"));
    }

    #[test]
    fn a_failed_run_keeps_the_item_todo() {
        let d = repo("loop-fail");
        let out = work(&d, "work", &mut |_, _| Ok(3), &|| 0).unwrap();
        let branch = "ek/0001-add-a-greeting";
        assert_eq!(
            out,
            Outcome::Failed {
                item: "0001".into(),
                branch: branch.into(),
                code: 3
            }
        );
        let item = git(
            &d,
            &[
                "show",
                &format!("{branch}:.ek/backlog/0001-add-a-greeting.md"),
            ],
        )
        .unwrap();
        assert!(item.contains("status: todo"));
        let feed = git(&d, &["show", &format!("{branch}:.ek/journal/feed.md")]).unwrap();
        assert!(feed.contains("FAILED (exit 3)"));
    }

    #[test]
    fn refuses_a_dirty_tree_and_idles_on_an_empty_backlog() {
        let d = repo("loop-dirty");
        fs::write(d.join("stray.txt"), "x").unwrap();
        assert!(work(&d, "work", &mut |_, _| Ok(0), &|| 0).is_err());
        fs::remove_file(d.join("stray.txt")).unwrap();
        fs::remove_dir_all(d.join(".ek/backlog")).unwrap();
        git(&d, &["commit", "-qam", "empty"]).unwrap();
        assert_eq!(
            work(&d, "work", &mut |_, _| Ok(0), &|| 0).unwrap(),
            Outcome::Idle
        );
    }
}
