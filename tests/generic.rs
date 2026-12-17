//! The motor must stay generic: nothing specific to any product or exercise
//! may appear in the motor's code or in the seed it plants.
//! If this test fails, move the specific part into the product's own harness.

use std::fs;
use std::path::Path;

const FORBIDDEN: &[&str] = &[
    "litictactoe",
    "tic-tac-toe",
    "tictactoe",
    "tic tac toe",
    "lichess",
];

fn scan(dir: &Path, hits: &mut Vec<String>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            scan(&path, hits);
        } else if let Ok(text) = fs::read_to_string(&path) {
            let lower = text.to_lowercase();
            for word in FORBIDDEN {
                if lower.contains(word) {
                    hits.push(format!("{} mentions '{word}'", path.display()));
                }
            }
        }
    }
}

#[test]
fn motor_and_seed_are_generic() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut hits = Vec::new();
    scan(&root.join("src"), &mut hits);
    scan(&root.join("seed"), &mut hits);
    assert!(
        hits.is_empty(),
        "motor or seed is not generic:\n{}",
        hits.join("\n")
    );
}
