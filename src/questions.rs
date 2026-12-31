//! The question queue.
//!
//! Every question for a human is a Markdown file in `.ek/questions/`.
//! Any tool can read or answer it: the terminal, an editor, a phone.
//! A loop that asks a question waits until the file says `status: answered`.

use std::fs;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

fn dir(root: &Path) -> PathBuf {
    root.join(".ek").join("questions")
}

pub(crate) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

struct Question {
    id: String,
    path: PathBuf,
    status: String,
    asked_by: String,
    assignee: String,
    text: String,
}

pub(crate) fn field<'a>(content: &'a str, name: &str) -> &'a str {
    content
        .lines()
        .find_map(|l| l.strip_prefix(name).and_then(|r| r.strip_prefix(':')))
        .map(str::trim)
        .unwrap_or("")
}

fn section(content: &str, heading: &str) -> String {
    let mut out = Vec::new();
    let mut inside = false;
    for line in content.lines() {
        if let Some(title) = line.strip_prefix("# ") {
            inside = title.trim() == heading;
        } else if inside {
            out.push(line);
        }
    }
    out.join("\n").trim().to_string()
}

fn load_all(root: &Path) -> Result<Vec<Question>, String> {
    let d = dir(root);
    if !d.is_dir() {
        return Err("no .ek/questions/ here. Run 'ek init' first.".into());
    }
    let mut qs = Vec::new();
    for entry in fs::read_dir(&d).map_err(|e| e.to_string())? {
        let path = entry.map_err(|e| e.to_string())?.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if !name.ends_with(".md") || name == "README.md" {
            continue;
        }
        let content = fs::read_to_string(&path).map_err(|e| e.to_string())?;
        qs.push(Question {
            id: field(&content, "id").to_string(),
            status: field(&content, "status").to_string(),
            asked_by: field(&content, "asked_by").to_string(),
            assignee: field(&content, "assignee").to_string(),
            text: section(&content, "Question"),
            path,
        });
    }
    qs.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(qs)
}

pub(crate) fn slug(text: &str) -> String {
    let s: String = text
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let words: Vec<&str> = s.split('-').filter(|w| !w.is_empty()).take(6).collect();
    words.join("-")
}

/// What the interview needs to know about an existing question.
pub struct Summary {
    pub status: String,
    pub text: String,
    pub answer: String,
}

pub fn summaries(root: &Path) -> Result<Vec<Summary>, String> {
    load_all(root)?
        .into_iter()
        .map(|q| {
            let content = fs::read_to_string(&q.path).map_err(|e| e.to_string())?;
            Ok(Summary {
                status: q.status,
                text: q.text,
                answer: section(&content, "Answer"),
            })
        })
        .collect()
}

/// Ids of open questions whose text is exactly `text`.
pub fn open_ids_with_text(root: &Path, text: &str) -> Result<Vec<String>, String> {
    Ok(load_all(root)?
        .into_iter()
        .filter(|q| q.status == "open" && q.text == text.trim())
        .map(|q| q.id)
        .collect())
}

/// Opens a question for `to` (a person or role; "human" when unspecified)
/// and returns its id.
pub fn ask(root: &Path, from: &str, to: &str, text: &str) -> Result<String, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("usage: ek ask [--from <name>] [--to <name>] <text>".into());
    }
    let next = load_all(root)?
        .iter()
        .filter_map(|q| q.id.parse::<u32>().ok())
        .max()
        .unwrap_or(0)
        + 1;
    let id = format!("{next:04}");
    let content = format!(
        "---\nid: {id}\nstatus: open\nasked_by: {from}\nassignee: {to}\nasked_at: {}\nanswered_at:\n---\n\n# Question\n\n{text}\n\n# Answer\n\n",
        now()
    );
    let path = dir(root).join(format!("{id}-{}.md", slug(text)));
    fs::write(&path, content).map_err(|e| e.to_string())?;
    Ok(id)
}

pub fn list(root: &Path, all: bool, to: Option<&str>) -> Result<(), String> {
    let qs = load_all(root)?;
    let shown: Vec<&Question> = qs
        .iter()
        .filter(|q| all || q.status == "open")
        .filter(|q| to.is_none_or(|t| q.assignee == t))
        .collect();
    if shown.is_empty() {
        println!("No open questions.");
    }
    for q in shown {
        let first = q.text.lines().next().unwrap_or("");
        println!(
            "[{}] {} ({} -> {}): {first}",
            q.id, q.status, q.asked_by, q.assignee
        );
    }
    Ok(())
}

pub fn answer(root: &Path, id: &str, text: &str) -> Result<(), String> {
    let qs = load_all(root)?;
    let q = qs
        .iter()
        .find(|q| q.id == id || q.id.trim_start_matches('0') == id.trim_start_matches('0'))
        .ok_or_else(|| format!("no question with id {id}"))?;
    if q.status == "answered" {
        return Err(format!("question {} is already answered", q.id));
    }
    let text = if text.trim().is_empty() {
        println!("{}\n", q.text);
        print!("> ");
        io::stdout().flush().ok();
        let mut line = String::new();
        io::stdin()
            .lock()
            .read_line(&mut line)
            .map_err(|e| e.to_string())?;
        line
    } else {
        text.to_string()
    };
    let text = text.trim();
    if text.is_empty() {
        return Err("empty answer; nothing saved".into());
    }
    let content = fs::read_to_string(&q.path).map_err(|e| e.to_string())?;
    let content = content
        .replacen("status: open", "status: answered", 1)
        .replacen("answered_at:", &format!("answered_at: {}", now()), 1);
    let content = format!("{}\n{text}\n", content.trim_end());
    fs::write(&q.path, content).map_err(|e| e.to_string())?;
    println!("Answered question {}.", q.id);
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn temp_dir(name: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("ek-test-{name}-{}-{}", std::process::id(), now()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn setup(name: &str) -> PathBuf {
        let d = temp_dir(name);
        fs::create_dir_all(dir(&d)).unwrap();
        d
    }

    #[test]
    fn ask_numbers_questions_in_order() {
        let d = setup("order");
        assert_eq!(
            ask(&d, "human", "human", "Which framework?").unwrap(),
            "0001"
        );
        assert_eq!(
            ask(&d, "interview", "owner", "What is the cost cap?").unwrap(),
            "0002"
        );
        let qs = load_all(&d).unwrap();
        assert_eq!(qs.len(), 2);
        assert_eq!(qs[1].asked_by, "interview");
        assert_eq!(qs[1].assignee, "owner");
        assert_eq!(qs[0].text, "Which framework?");
    }

    #[test]
    fn answer_closes_question() {
        let d = setup("answer");
        ask(&d, "human", "human", "Which framework?").unwrap();
        answer(&d, "1", "axum").unwrap();
        let q = &load_all(&d).unwrap()[0];
        assert_eq!(q.status, "answered");
        let content = fs::read_to_string(&q.path).unwrap();
        assert_eq!(section(&content, "Answer"), "axum");
        assert!(answer(&d, "0001", "again").is_err());
    }

    #[test]
    fn empty_question_is_rejected() {
        let d = setup("empty");
        assert!(ask(&d, "human", "human", "   ").is_err());
    }

    #[test]
    fn list_filters_by_assignee() {
        let d = setup("assignee");
        ask(&d, "loop", "finance", "Approve invoice?").unwrap();
        ask(&d, "loop", "ops", "Schedule visit?").unwrap();
        assert!(list(&d, false, Some("finance")).is_ok());
        let qs = load_all(&d).unwrap();
        assert_eq!(qs.iter().filter(|q| q.assignee == "finance").count(), 1);
    }
}
