//! Planting the seed: the minimal harness that `ek init` writes into a repo.
//!
//! The seed files live in `seed/` in this repository and are embedded in the
//! binary, so `ek` is a single file with nothing else to install.

use std::fs;
use std::path::Path;

/// (destination relative to the repo root, contents)
const FILES: &[(&str, &str)] = &[
    (".ek/goal.md", include_str!("../seed/goal.md")),
    (".ek/checklist.md", include_str!("../seed/checklist.md")),
    (".ek/policy.toml", include_str!("../seed/policy.toml")),
    (
        ".ek/questions/README.md",
        include_str!("../seed/questions.md"),
    ),
    (".ek/journal/README.md", include_str!("../seed/journal.md")),
    (".ek/journal/feed.md", "# Feed\n\n"),
    (".ek/backlog/README.md", include_str!("../seed/backlog.md")),
    (".ek/loops/work.md", include_str!("../seed/loop-work.md")),
];

const AGENTS: &str = include_str!("../seed/AGENTS.md");

pub fn plant(root: &Path, spec: Option<&str>) -> Result<(), String> {
    let ek = root.join(".ek");
    if ek.exists() {
        return Err(".ek/ already exists; the seed is planted here.".into());
    }
    if let Some(s) = spec
        && !root.join(s).is_file()
    {
        return Err(format!("spec file '{s}' not found"));
    }
    for (dest, contents) in FILES {
        write(&root.join(dest), contents)?;
    }
    let spec_line = match spec {
        Some(s) => format!("spec = \"{}\"\n", s.replace('\\', "/")),
        None => "# spec = \"path/to/spec.md\"\n".to_string(),
    };
    let config = format!(
        "# ek configuration for this repository. Not secret: versioned with the code.\n\
         # Secrets (API keys) never go here; ek reads them from the environment.\n\
         seed_version = \"{}\"\n{spec_line}\n\
         # Model prices in US dollars per million tokens, used for the cost ledger\n\
         # and the brake when the provider does not report the cost itself.\n\
         # price_input_per_mtok = 0.0\n\
         # price_output_per_mtok = 0.0\n\
         \n\
         # Image for 'ek cage'. It must contain the agent you run in it.\n\
         # cage_image = \"debian:stable-slim\"\n",
        env!("CARGO_PKG_VERSION")
    );
    write(&ek.join("ek.toml"), &config)?;

    let agents = root.join("AGENTS.md");
    if agents.exists() {
        println!("AGENTS.md already exists; left untouched. Merge .ek/AGENTS.seed.md by hand.");
        write(&ek.join("AGENTS.seed.md"), AGENTS)?;
    } else {
        write(&agents, AGENTS)?;
    }

    println!("Seed planted in .ek/");
    println!("Next: write or review .ek/goal.md, then run 'ek questions'.");
    Ok(())
}

fn write(path: &Path, contents: &str) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    fs::write(path, contents).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plants_all_files_once() {
        let dir = crate::questions::tests::temp_dir("plant");
        plant(&dir, None).unwrap();
        for (dest, _) in FILES {
            assert!(dir.join(dest).is_file(), "{dest} missing");
        }
        assert!(dir.join(".ek/ek.toml").is_file());
        assert!(dir.join("AGENTS.md").is_file());
        assert!(plant(&dir, None).is_err(), "second plant must fail");
    }

    #[test]
    fn rejects_missing_spec() {
        let dir = crate::questions::tests::temp_dir("spec");
        assert!(plant(&dir, Some("nope.md")).is_err());
        assert!(!dir.join(".ek").exists());
    }
}
