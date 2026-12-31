//! The backlog: work items in `.ek/backlog/`, one Markdown file each.
//!
//! ```text
//! ---
//! id: 0001
//! status: todo        (todo, doing or done)
//! rank: 10            (lower comes first; set by the project's own criteria)
//! ---
//!
//! # <title>
//!
//! <what to do and how we know it is done>
//! ```
//!
//! The motor does not choose an ordering method: whoever orders the backlog
//! writes `rank`, following the criteria the project chose in its interview.

use crate::questions::{field, slug};
use std::fs;
use std::path::{Path, PathBuf};

pub fn dir(root: &Path) -> PathBuf {
    root.join(".ek").join("backlog")
}

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub id: String,
    pub status: String,
    /// `None` when missing or not a number: such items come last.
    pub rank: Option<f64>,
    pub title: String,
    pub path: PathBuf,
}

impl Item {
    /// Branch name for this item, e.g. `ek/0003-fix-the-login`.
    pub fn branch(&self) -> String {
        let s = slug(&self.title);
        if s.is_empty() {
            format!("ek/{}", self.id)
        } else {
            format!("ek/{}-{s}", self.id)
        }
    }
}

fn title(content: &str) -> String {
    content
        .lines()
        .find_map(|l| l.strip_prefix("# "))
        .unwrap_or("")
        .trim()
        .to_string()
}

/// Every item, best rank first; ties by id.
pub fn load(root: &Path) -> Result<Vec<Item>, String> {
    let d = dir(root);
    if !d.is_dir() {
        return Ok(Vec::new());
    }
    let mut items = Vec::new();
    for entry in fs::read_dir(&d).map_err(|e| format!("{}: {e}", d.display()))? {
        let path = entry.map_err(|e| e.to_string())?.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if !name.ends_with(".md") || name == "README.md" {
            continue;
        }
        let content = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        items.push(Item {
            id: field(&content, "id").to_string(),
            status: field(&content, "status").to_string(),
            rank: field(&content, "rank").parse().ok(),
            title: title(&content),
            path,
        });
    }
    items.sort_by(|a, b| {
        let ra = a.rank.unwrap_or(f64::INFINITY);
        let rb = b.rank.unwrap_or(f64::INFINITY);
        ra.total_cmp(&rb).then_with(|| a.id.cmp(&b.id))
    });
    Ok(items)
}

/// The item a work loop takes next: the best ranked `todo`.
pub fn next(root: &Path) -> Result<Option<Item>, String> {
    Ok(load(root)?.into_iter().find(|i| i.status == "todo"))
}

/// Changes the `status:` line of an item.
pub fn set_status(item: &Item, status: &str) -> Result<(), String> {
    let content =
        fs::read_to_string(&item.path).map_err(|e| format!("{}: {e}", item.path.display()))?;
    let mut done = false;
    let lines: Vec<String> = content
        .lines()
        .map(|l| {
            if !done && l.trim_start().starts_with("status:") {
                done = true;
                format!("status: {status}")
            } else {
                l.to_string()
            }
        })
        .collect();
    if !done {
        return Err(format!("{}: no status line", item.path.display()));
    }
    fs::write(&item.path, lines.join("\n") + "\n")
        .map_err(|e| format!("{}: {e}", item.path.display()))
}

/// `ek backlog add <title>`: a new `todo` item, ranked after the others.
pub fn add(root: &Path, title: &str) -> Result<String, String> {
    let title = title.trim();
    if title.is_empty() {
        return Err("usage: ek backlog add <title>".into());
    }
    let items = load(root)?;
    let next_id = items
        .iter()
        .filter_map(|i| i.id.parse::<u32>().ok())
        .max()
        .unwrap_or(0)
        + 1;
    let rank = items.iter().filter_map(|i| i.rank).fold(0.0_f64, f64::max) + 10.0;
    let id = format!("{next_id:04}");
    let d = dir(root);
    fs::create_dir_all(&d).map_err(|e| format!("{}: {e}", d.display()))?;
    let path = d.join(format!("{id}-{}.md", slug(title)));
    let content = format!(
        "---\nid: {id}\nstatus: todo\nrank: {rank}\n---\n\n# {title}\n\n\
         <What to do, and how we know it is done.>\n"
    );
    fs::write(&path, content).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(id)
}

/// `ek backlog`: items not done, in order.
pub fn list(root: &Path) -> Result<(), String> {
    let open: Vec<Item> = load(root)?
        .into_iter()
        .filter(|i| i.status != "done")
        .collect();
    if open.is_empty() {
        println!("The backlog is empty. Add an item with 'ek backlog add <title>'.");
    }
    for i in open {
        let rank = i.rank.map(|r| r.to_string()).unwrap_or_else(|| "-".into());
        println!("{}  {:<5}  rank {:<6} {}", i.id, i.status, rank, i.title);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(root: &Path, file: &str, status: &str, rank: &str, title: &str) {
        let d = dir(root);
        fs::create_dir_all(&d).unwrap();
        let id = &file[..4];
        fs::write(
            d.join(file),
            format!("---\nid: {id}\nstatus: {status}\nrank: {rank}\n---\n\n# {title}\n\nBody.\n"),
        )
        .unwrap();
    }

    #[test]
    fn next_is_the_best_ranked_todo() {
        let d = crate::questions::tests::temp_dir("backlog-next");
        item(&d, "0001-a.md", "todo", "30", "Third");
        item(&d, "0002-b.md", "todo", "10", "First");
        item(&d, "0003-c.md", "done", "1", "Already done");
        item(&d, "0004-d.md", "todo", "", "Unranked");
        let order: Vec<String> = load(&d).unwrap().into_iter().map(|i| i.title).collect();
        assert_eq!(order, ["Already done", "First", "Third", "Unranked"]);
        assert_eq!(next(&d).unwrap().unwrap().title, "First");
    }

    #[test]
    fn empty_or_missing_backlog_has_no_next() {
        let d = crate::questions::tests::temp_dir("backlog-empty");
        assert_eq!(next(&d).unwrap(), None);
    }

    #[test]
    fn add_numbers_and_ranks_after_the_rest() {
        let d = crate::questions::tests::temp_dir("backlog-add");
        item(&d, "0001-a.md", "todo", "25", "A");
        let id = add(&d, "Fix the login page").unwrap();
        assert_eq!(id, "0002");
        let added = load(&d).unwrap().pop().unwrap();
        assert_eq!(added.rank, Some(35.0));
        assert_eq!(added.status, "todo");
        assert_eq!(added.branch(), "ek/0002-fix-the-login-page");
        assert!(add(&d, "  ").is_err());
    }

    #[test]
    fn status_changes_keep_the_rest_of_the_file() {
        let d = crate::questions::tests::temp_dir("backlog-status");
        item(&d, "0001-a.md", "todo", "1", "A");
        let i = next(&d).unwrap().unwrap();
        set_status(&i, "doing").unwrap();
        assert_eq!(load(&d).unwrap()[0].status, "doing");
        let text = fs::read_to_string(&i.path).unwrap();
        assert!(text.contains("# A\n\nBody."));
        assert_eq!(next(&d).unwrap(), None);
    }
}
