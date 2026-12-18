//! Cost ledger and cost brake.
//!
//! Every model call is recorded in `.ek/ledger.csv`. Before a call, the brake
//! compares what was spent today and this month (UTC) with the caps in
//! `.ek/policy.toml`. With no cap set, only the interview may call a model:
//! the interview is what asks for the cap.

use std::fs;
use std::io::Write;
use std::path::Path;

const HEADER: &str = "time,purpose,model,input_tokens,output_tokens,cost_usd\n";

/// The only purpose allowed to call a model before a cost cap exists.
pub const INTERVIEW: &str = "interview";

/// Tokens used by one call, plus its cost when the provider reports it.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Usage {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub reported_cost: Option<f64>,
}

/// Prices in US dollars per million tokens, from `.ek/ek.toml`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Prices {
    pub input: f64,
    pub output: f64,
}

/// Caps in US dollars from `.ek/policy.toml`. `None` means not set.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Caps {
    pub per_day: Option<f64>,
    pub per_month: Option<f64>,
}

impl Caps {
    fn any(&self) -> bool {
        self.per_day.is_some() || self.per_month.is_some()
    }
}

/// Value of `key = value` in a TOML-like file, inside `section`
/// (`None` = before any section). Quotes around the value are removed.
pub fn value(text: &str, section: Option<&str>, key: &str) -> Option<String> {
    let mut current: Option<String> = None;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('#') {
            continue;
        }
        // Strip a trailing comment, but not a '#' inside quotes.
        let line = match line.find(" #") {
            Some(i) if line[..i].matches('"').count() % 2 == 0 => line[..i].trim(),
            _ => line,
        };
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            current = Some(name.trim().to_string());
            continue;
        }
        if current.as_deref() != section {
            continue;
        }
        if let Some((k, v)) = line.split_once('=')
            && k.trim() == key
        {
            let v = v.trim();
            if v.starts_with('[') {
                return Some(v.to_string());
            }
            return Some(v.trim_matches('"').to_string());
        }
    }
    None
}

/// A one-line TOML array of strings, e.g. `allow = ["a.com", "b.org"]`.
pub fn list(text: &str, section: Option<&str>, key: &str) -> Vec<String> {
    value(text, section, key)
        .map(|v| {
            v.trim_start_matches('[')
                .trim_end_matches(']')
                .split(',')
                .map(|s| s.trim().trim_matches('"').to_string())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

fn number(text: &str, section: Option<&str>, key: &str) -> Option<f64> {
    value(text, section, key)?.parse::<f64>().ok()
}

pub fn read_caps(root: &Path) -> Caps {
    let text = fs::read_to_string(root.join(".ek/policy.toml")).unwrap_or_default();
    let positive = |k| number(&text, Some("cost"), k).filter(|v| *v > 0.0);
    Caps {
        per_day: positive("cap_per_day"),
        per_month: positive("cap_per_month"),
    }
}

pub fn read_prices(root: &Path) -> Option<Prices> {
    let text = fs::read_to_string(root.join(".ek/ek.toml")).ok()?;
    Some(Prices {
        input: number(&text, None, "price_input_per_mtok")?,
        output: number(&text, None, "price_output_per_mtok")?,
    })
}

/// Cost of a call: the provider's figure when given, else tokens times prices.
pub fn cost_of(usage: &Usage, prices: Option<Prices>) -> Option<f64> {
    usage.reported_cost.or_else(|| {
        prices.map(|p| {
            (usage.input_tokens as f64 * p.input + usage.output_tokens as f64 * p.output)
                / 1_000_000.0
        })
    })
}

/// (year, month) in UTC for a Unix time, without a date library
/// (Howard Hinnant's civil-from-days algorithm).
pub fn year_month(unix: u64) -> (i64, u32) {
    let (y, m, _) = civil(unix);
    (y, m)
}

/// `YYYY-MM-DD` in UTC.
pub fn date(unix: u64) -> String {
    let (y, m, d) = civil(unix);
    format!("{y:04}-{m:02}-{d:02}")
}

fn civil(unix: u64) -> (i64, u32, u32) {
    let z = (unix / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + if month <= 2 { 1 } else { 0 };
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    (year, month, day)
}

/// Calls recorded at or after `from`: total known cost, and how many calls
/// have no known cost.
pub fn since(root: &Path, from: u64) -> (f64, usize) {
    let text = fs::read_to_string(root.join(".ek/ledger.csv")).unwrap_or_default();
    let mut total = 0.0;
    let mut unknown = 0;
    for line in text.lines().skip(1) {
        let cols: Vec<&str> = line.split(',').collect();
        match cols.first().and_then(|t| t.parse::<u64>().ok()) {
            Some(t) if t >= from => match cols.get(5).and_then(|c| c.parse::<f64>().ok()) {
                Some(c) => total += c,
                None => unknown += 1,
            },
            _ => {}
        }
    }
    (total, unknown)
}

/// Money spent so far.
#[derive(Debug, Default, PartialEq)]
pub struct Spent {
    pub today: f64,
    pub month: f64,
    pub calls: usize,
    /// Calls whose cost is unknown (no prices and none reported).
    pub unknown: usize,
}

pub fn spent(root: &Path, now: u64) -> Spent {
    let text = fs::read_to_string(root.join(".ek/ledger.csv")).unwrap_or_default();
    let mut s = Spent::default();
    for line in text.lines().skip(1) {
        let cols: Vec<&str> = line.split(',').collect();
        let Some(time) = cols.first().and_then(|t| t.parse::<u64>().ok()) else {
            continue;
        };
        let same_month = year_month(time) == year_month(now);
        let same_day = time / 86_400 == now / 86_400;
        if !same_month {
            continue;
        }
        s.calls += 1;
        match cols.get(5).and_then(|c| c.parse::<f64>().ok()) {
            Some(c) => {
                s.month += c;
                if same_day {
                    s.today += c;
                }
            }
            None => s.unknown += 1,
        }
    }
    s
}

/// The brake: may a call for `purpose` happen now?
pub fn check(root: &Path, purpose: &str, now: u64) -> Result<(), String> {
    let caps = read_caps(root);
    if !caps.any() {
        return if purpose == INTERVIEW {
            Ok(())
        } else {
            Err(
                "no cost cap in .ek/policy.toml: only the interview may call a model. \
                 Set cap_per_day or cap_per_month under [cost]."
                    .into(),
            )
        };
    }
    if read_prices(root).is_none() {
        return Err("a cost cap is set but model prices are not: add \
                    price_input_per_mtok and price_output_per_mtok to .ek/ek.toml"
            .into());
    }
    let s = spent(root, now);
    if let Some(cap) = caps.per_day
        && s.today >= cap
    {
        return Err(format!(
            "brake: spent {:.4} USD today, cap is {cap} USD (cap_per_day in .ek/policy.toml)",
            s.today
        ));
    }
    if let Some(cap) = caps.per_month
        && s.month >= cap
    {
        return Err(format!(
            "brake: spent {:.4} USD this month, cap is {cap} USD (cap_per_month in .ek/policy.toml)",
            s.month
        ));
    }
    Ok(())
}

/// Appends one call to the ledger and returns its cost, when known.
pub fn record(
    root: &Path,
    purpose: &str,
    model: &str,
    usage: &Usage,
    now: u64,
) -> Result<Option<f64>, String> {
    let path = root.join(".ek/ledger.csv");
    let cost = cost_of(usage, read_prices(root));
    let new = !path.exists();
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let clean = |s: &str| s.replace([',', '\n'], " ");
    let line = format!(
        "{}{now},{},{},{},{},{}\n",
        if new { HEADER } else { "" },
        clean(purpose),
        clean(model),
        usage.input_tokens,
        usage.output_tokens,
        cost.map(|c| format!("{c:.6}")).unwrap_or_default(),
    );
    file.write_all(line.as_bytes())
        .map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(cost)
}

/// `ek cost`: what was spent against the caps.
pub fn report(root: &Path, now: u64) -> Result<(), String> {
    if !root.join(".ek").is_dir() {
        return Err("no .ek/ here. Run 'ek init' first.".into());
    }
    let caps = read_caps(root);
    let s = spent(root, now);
    let cap = |c: Option<f64>| c.map(|v| format!("{v} USD")).unwrap_or("not set".into());
    println!("Today:      {:.4} USD (cap {})", s.today, cap(caps.per_day));
    println!(
        "This month: {:.4} USD (cap {})",
        s.month,
        cap(caps.per_month)
    );
    println!("Calls this month: {}", s.calls);
    if s.unknown > 0 {
        println!(
            "{} call(s) with unknown cost: set prices in .ek/ek.toml.",
            s.unknown
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // 2026-12-17 12:00:00 UTC
    const NOW: u64 = 1_797_508_800;
    const DAY: u64 = 86_400;

    fn repo(name: &str, policy: &str, config: &str) -> std::path::PathBuf {
        let d = crate::questions::tests::temp_dir(name);
        fs::create_dir_all(d.join(".ek")).unwrap();
        fs::write(d.join(".ek/policy.toml"), policy).unwrap();
        fs::write(d.join(".ek/ek.toml"), config).unwrap();
        d
    }

    const PRICES: &str = "price_input_per_mtok = 1.0\nprice_output_per_mtok = 2.0\n";

    #[test]
    fn dates_are_utc() {
        assert_eq!(date(0), "1970-01-01");
        assert_eq!(date(1_797_634_924), "2026-12-18");
        assert_eq!(date(951_782_400), "2000-02-29");
    }

    #[test]
    fn since_sums_calls_from_a_time() {
        let d = repo("cost-since", "", "");
        fs::write(
            d.join(".ek/ledger.csv"),
            format!("{HEADER}10,agent,m,1,1,0.5\n20,agent,m,1,1,0.25\n30,agent,m,1,1,\n"),
        )
        .unwrap();
        assert_eq!(since(&d, 15), (0.25, 1));
    }

    #[test]
    fn year_month_is_utc_calendar() {
        assert_eq!(year_month(0), (1970, 1));
        assert_eq!(year_month(NOW), (2026, 12));
        assert_eq!(year_month(951_782_400), (2000, 2)); // 2000-02-29
    }

    #[test]
    fn reads_values_inside_sections_only() {
        let text = "cap_per_day = 9\n[cost]\ncap_per_day = 3 # dollars\n[other]\ncap_per_day = 7\n";
        assert_eq!(number(text, Some("cost"), "cap_per_day"), Some(3.0));
        assert_eq!(number(text, None, "cap_per_day"), Some(9.0));
    }

    #[test]
    fn reads_string_lists() {
        let text = "[network]\nallow = [\"crates.io\", \"static.crates.io\"] # registries\n";
        assert_eq!(
            list(text, Some("network"), "allow"),
            vec!["crates.io", "static.crates.io"]
        );
        assert!(list("[network]\nallow = []\n", Some("network"), "allow").is_empty());
    }

    #[test]
    fn zero_cap_means_not_set() {
        let d = repo("caps", "[cost]\ncap_per_day = 0\ncap_per_month = 50\n", "");
        assert_eq!(
            read_caps(&d),
            Caps {
                per_day: None,
                per_month: Some(50.0)
            }
        );
    }

    #[test]
    fn reported_cost_wins_over_prices() {
        let p = Some(Prices {
            input: 1.0,
            output: 2.0,
        });
        let mut u = Usage {
            input_tokens: 1_000_000,
            output_tokens: 500_000,
            reported_cost: None,
        };
        assert_eq!(cost_of(&u, p), Some(2.0));
        u.reported_cost = Some(0.5);
        assert_eq!(cost_of(&u, p), Some(0.5));
        u.reported_cost = None;
        assert_eq!(cost_of(&u, None), None);
    }

    #[test]
    fn without_cap_only_the_interview_runs() {
        let d = repo("nocap", "[cost]\ncap_per_day = 0\n", "");
        assert!(check(&d, INTERVIEW, NOW).is_ok());
        assert!(check(&d, "work", NOW).is_err());
    }

    #[test]
    fn cap_needs_prices() {
        let d = repo("noprices", "[cost]\ncap_per_day = 1\n", "");
        assert!(check(&d, INTERVIEW, NOW).is_err());
    }

    #[test]
    fn daily_brake_stops_and_resets_next_day() {
        let d = repo("daily", "[cost]\ncap_per_day = 1\n", PRICES);
        let u = Usage {
            input_tokens: 1_000_000,
            output_tokens: 0,
            reported_cost: None,
        };
        assert_eq!(record(&d, "work", "m", &u, NOW).unwrap(), Some(1.0));
        assert!(check(&d, "work", NOW).unwrap_err().contains("today"));
        assert!(check(&d, "work", NOW + DAY).is_ok());
    }

    #[test]
    fn monthly_brake_counts_the_whole_month() {
        let d = repo("monthly", "[cost]\ncap_per_month = 2\n", PRICES);
        let u = Usage {
            input_tokens: 1_000_000,
            output_tokens: 0,
            reported_cost: None,
        };
        record(&d, "work", "m", &u, NOW - 3 * DAY).unwrap();
        assert!(check(&d, "work", NOW).is_ok());
        record(&d, "work", "m", &u, NOW - DAY).unwrap();
        assert!(check(&d, "work", NOW).unwrap_err().contains("month"));
        let s = spent(&d, NOW);
        assert_eq!((s.calls, s.today, s.month), (2, 0.0, 2.0));
    }

    #[test]
    fn ledger_keeps_unknown_costs_visible() {
        let d = repo("unknown", "", "");
        let u = Usage {
            input_tokens: 10,
            output_tokens: 5,
            reported_cost: None,
        };
        assert_eq!(record(&d, INTERVIEW, "m,odel", &u, NOW).unwrap(), None);
        let text = fs::read_to_string(d.join(".ek/ledger.csv")).unwrap();
        assert!(text.starts_with(HEADER));
        assert!(text.contains(",interview,m odel,10,5,\n"));
        assert_eq!(spent(&d, NOW).unknown, 1);
    }
}
