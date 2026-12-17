//! The interview: the seed's first job.
//!
//! A model compares the spec with `.ek/checklist.md` and with the questions
//! already answered, and ek opens a question only for what is still missing.
//! Asking something the spec already settles is a failure too: unneeded
//! questions cost human time.

use crate::cost::{self, Usage};
use crate::questions;
use serde_json::{Value, json};
use std::env;
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

const ASKER: &str = "interview";

const SYSTEM: &str = "You are the interview step of ek, a tool that prepares a software \
repository for work by coding agents. You compare a project's spec with a checklist of \
things every project must settle before coding. You ask the human only about checklist \
items that are still open. Asking about something the spec or an answered question \
already settles is a mistake, because it wastes the human's time. Reply with JSON only.";

/// What a model returned: the text and what it cost in tokens.
pub struct Completion {
    pub text: String,
    pub usage: Usage,
}

/// A chat model. The real one calls an HTTP API; tests use a fake.
pub trait Model {
    fn name(&self) -> &str;
    fn complete(&self, system: &str, user: &str) -> Result<Completion, String>;
}

/// Reads an OpenAI-compatible chat completion response.
/// `usage.cost` is OpenRouter's figure in US dollars, when present.
pub fn parse_completion(v: &Value) -> Result<Completion, String> {
    let text = v["choices"][0]["message"]["content"]
        .as_str()
        .ok_or_else(|| format!("model API response has no content: {v}"))?
        .to_string();
    let u = &v["usage"];
    Ok(Completion {
        text,
        usage: Usage {
            input_tokens: u["prompt_tokens"].as_u64().unwrap_or(0),
            output_tokens: u["completion_tokens"].as_u64().unwrap_or(0),
            reported_cost: u["cost"].as_f64(),
        },
    })
}

/// A model behind an OpenAI-compatible chat completions API
/// (OpenRouter, DeepSeek and others). Configured from the environment:
/// `EK_API_KEY` (required), `EK_MODEL` (required), `EK_API_BASE`
/// (default `https://openrouter.ai/api/v1`).
pub struct HttpModel {
    base: String,
    key: String,
    model: String,
}

impl HttpModel {
    pub fn from_env() -> Result<Self, String> {
        let key = env::var("EK_API_KEY").map_err(|_| "EK_API_KEY is not set".to_string())?;
        let model = env::var("EK_MODEL")
            .map_err(|_| "EK_MODEL is not set (e.g. deepseek-flash)".to_string())?;
        let base =
            env::var("EK_API_BASE").unwrap_or_else(|_| "https://openrouter.ai/api/v1".into());
        Ok(Self {
            base: base.trim_end_matches('/').to_string(),
            key,
            model,
        })
    }
}

impl Model for HttpModel {
    fn name(&self) -> &str {
        &self.model
    }

    fn complete(&self, system: &str, user: &str) -> Result<Completion, String> {
        let body = json!({
            "model": self.model,
            "messages": [
                {"role": "system", "content": system},
                {"role": "user", "content": user},
            ],
            "temperature": 0,
        });
        let mut resp = ureq::post(format!("{}/chat/completions", self.base))
            .header("Authorization", format!("Bearer {}", self.key))
            .send_json(&body)
            .map_err(|e| format!("model API: {e}"))?;
        let v: Value = resp
            .body_mut()
            .read_json()
            .map_err(|e| format!("model API response: {e}"))?;
        parse_completion(&v)
    }
}

/// One question the model wants to ask.
#[derive(Debug, PartialEq)]
pub struct Ask {
    pub item: String,
    pub question: String,
}

/// Path of the spec recorded in `.ek/ek.toml`.
fn spec_path(root: &Path) -> Result<String, String> {
    let config = fs::read_to_string(root.join(".ek/ek.toml"))
        .map_err(|_| "no .ek/ek.toml here. Run 'ek init --spec <path>' first.".to_string())?;
    config
        .lines()
        .filter_map(|l| l.trim().strip_prefix("spec"))
        .filter_map(|r| r.trim_start().strip_prefix('='))
        .map(|v| v.trim().trim_matches('"').to_string())
        .find(|v| !v.is_empty())
        .ok_or_else(|| "no spec in .ek/ek.toml. Add: spec = \"path/to/spec.md\"".to_string())
}

pub fn build_prompt(checklist: &str, spec: &str, known: &[questions::Summary]) -> String {
    let mut decided = String::new();
    let mut pending = String::new();
    for q in known {
        if q.status == "answered" {
            decided.push_str(&format!("- Q: {}\n  A: {}\n", q.text, q.answer));
        } else {
            pending.push_str(&format!("- {}\n", q.text));
        }
    }
    if decided.is_empty() {
        decided.push_str("(none)\n");
    }
    if pending.is_empty() {
        pending.push_str("(none)\n");
    }
    format!(
        "# Checklist\n\n{checklist}\n\n# Spec\n\n{spec}\n\n\
         # Decisions already answered by the human\n\n{decided}\n\
         # Questions already open (do not repeat them)\n\n{pending}\n\
         # Task\n\n\
         For each checklist item, decide whether the spec or the answered decisions settle it, \
         explicitly or clearly. For every item that is NOT settled and has no open question, \
         write one short, concrete question for the human. A partly settled item gets a \
         question only about the missing part.\n\n\
         Reply with this JSON and nothing else:\n\
         {{\"questions\": [{{\"item\": \"<checklist item>\", \"question\": \"<question>\"}}]}}\n\
         Use an empty list if everything is settled."
    )
}

/// Parses the model's reply, tolerating a Markdown code fence around the JSON.
pub fn parse_reply(reply: &str) -> Result<Vec<Ask>, String> {
    let start = reply.find('{').ok_or("model reply has no JSON object")?;
    let end = reply.rfind('}').ok_or("model reply has no JSON object")?;
    let v: Value = serde_json::from_str(&reply[start..=end])
        .map_err(|e| format!("model reply is not valid JSON: {e}"))?;
    let list = v["questions"]
        .as_array()
        .ok_or("model reply has no \"questions\" list")?;
    Ok(list
        .iter()
        .filter_map(|q| {
            let question = q["question"].as_str()?.trim().to_string();
            (!question.is_empty()).then(|| Ask {
                item: q["item"].as_str().unwrap_or("").trim().to_string(),
                question,
            })
        })
        .collect())
}

/// The result of an interview run.
#[derive(Debug)]
pub struct Outcome {
    pub opened: Vec<String>,
    pub cost: Option<f64>,
}

/// Runs the interview: checks the brake, asks the model, records the cost,
/// and opens the questions.
pub fn run(root: &Path, model: &dyn Model) -> Result<Outcome, String> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let spec_file = spec_path(root)?;
    let spec = fs::read_to_string(root.join(&spec_file))
        .map_err(|e| format!("spec '{spec_file}': {e}"))?;
    let checklist = fs::read_to_string(root.join(".ek/checklist.md"))
        .map_err(|e| format!(".ek/checklist.md: {e}"))?;
    let known = questions::summaries(root)?;
    cost::check(root, cost::INTERVIEW, now)?;
    let reply = model.complete(SYSTEM, &build_prompt(&checklist, &spec, &known))?;
    let spent = cost::record(root, cost::INTERVIEW, model.name(), &reply.usage, now)?;
    let reply = reply.text;
    let mut ids = Vec::new();
    for ask in parse_reply(&reply)? {
        // Stored questions carry a "Checklist item:" line after the question,
        // so compare with the first paragraph only.
        let duplicate = known.iter().any(|q| {
            let first = q.text.split("\n\n").next().unwrap_or("").trim();
            first.eq_ignore_ascii_case(&ask.question)
        });
        if duplicate {
            continue;
        }
        let text = if ask.item.is_empty() {
            ask.question
        } else {
            format!("{}\n\nChecklist item: {}", ask.question, ask.item)
        };
        ids.push(questions::ask(root, ASKER, "human", &text)?);
    }
    Ok(Outcome {
        opened: ids,
        cost: spent,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct Fake {
        reply: String,
        seen: RefCell<String>,
    }

    impl Model for Fake {
        fn name(&self) -> &str {
            "fake"
        }

        fn complete(&self, _system: &str, user: &str) -> Result<Completion, String> {
            *self.seen.borrow_mut() = user.to_string();
            Ok(Completion {
                text: self.reply.clone(),
                usage: Usage {
                    input_tokens: 1000,
                    output_tokens: 100,
                    reported_cost: None,
                },
            })
        }
    }

    fn planted(name: &str) -> std::path::PathBuf {
        let d = crate::questions::tests::temp_dir(name);
        fs::write(d.join("SPEC.md"), "# Spec\n\nWritten in Go.\n").unwrap();
        crate::seed::plant(&d, Some("SPEC.md")).unwrap();
        d
    }

    #[test]
    fn parses_fenced_json() {
        let reply = "```json\n{\"questions\": [{\"item\": \"Framework\", \"question\": \"Which web framework?\"}]}\n```";
        assert_eq!(
            parse_reply(reply).unwrap(),
            vec![Ask {
                item: "Framework".into(),
                question: "Which web framework?".into()
            }]
        );
    }

    #[test]
    fn empty_list_means_nothing_to_ask() {
        assert!(parse_reply("{\"questions\": []}").unwrap().is_empty());
    }

    #[test]
    fn rejects_non_json() {
        assert!(parse_reply("I think you should ask about the framework.").is_err());
    }

    #[test]
    fn prompt_carries_spec_checklist_and_answers() {
        let known = vec![questions::Summary {
            status: "answered".into(),
            text: "Cost cap?".into(),
            answer: "10 USD a day".into(),
        }];
        let p = build_prompt("- [ ] Language", "Written in Go.", &known);
        assert!(p.contains("- [ ] Language"));
        assert!(p.contains("Written in Go."));
        assert!(p.contains("A: 10 USD a day"));
    }

    #[test]
    fn opens_questions_from_the_model_and_skips_duplicates() {
        let d = planted("interview");
        questions::ask(&d, "human", "human", "Which web framework?").unwrap();
        let model = Fake {
            reply: "{\"questions\": [\
                {\"item\": \"Framework\", \"question\": \"Which web framework?\"},\
                {\"item\": \"Cost cap\", \"question\": \"What is the daily cost cap?\"}]}"
                .into(),
            seen: RefCell::new(String::new()),
        };
        let out = run(&d, &model).unwrap();
        assert_eq!(out.opened, vec!["0002"]);
        assert_eq!(out.cost, None);
        let ledger = fs::read_to_string(d.join(".ek/ledger.csv")).unwrap();
        assert!(ledger.contains(",interview,fake,1000,100,"));
        assert!(model.seen.borrow().contains("Written in Go."));
        assert!(model.seen.borrow().contains("Which web framework?"));
    }

    #[test]
    fn needs_a_spec() {
        let d = crate::questions::tests::temp_dir("nospec");
        crate::seed::plant(&d, None).unwrap();
        let model = Fake {
            reply: "{\"questions\": []}".into(),
            seen: RefCell::new(String::new()),
        };
        assert!(run(&d, &model).is_err());
    }

    #[test]
    fn brake_stops_the_call_before_the_model() {
        let d = planted("brake");
        fs::write(d.join(".ek/policy.toml"), "[cost]\ncap_per_day = 1\n").unwrap();
        let model = Fake {
            reply: "{\"questions\": []}".into(),
            seen: RefCell::new(String::new()),
        };
        assert!(run(&d, &model).unwrap_err().contains("prices"));
        assert!(model.seen.borrow().is_empty(), "model must not be called");
    }

    #[test]
    fn reads_usage_and_reported_cost() {
        let v = json!({
            "choices": [{"message": {"content": "hi"}}],
            "usage": {"prompt_tokens": 12, "completion_tokens": 3, "cost": 0.0021}
        });
        let c = parse_completion(&v).unwrap();
        assert_eq!(c.text, "hi");
        assert_eq!(
            c.usage,
            Usage {
                input_tokens: 12,
                output_tokens: 3,
                reported_cost: Some(0.0021)
            }
        );
    }

    #[test]
    fn running_twice_does_not_repeat_questions() {
        let d = planted("twice");
        let model = Fake {
            reply: "{\"questions\": [{\"item\": \"Framework\", \"question\": \"Which web framework?\"}]}"
                .into(),
            seen: RefCell::new(String::new()),
        };
        assert_eq!(run(&d, &model).unwrap().opened, vec!["0001"]);
        assert!(run(&d, &model).unwrap().opened.is_empty());
    }
}
