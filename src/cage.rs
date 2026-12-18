//! `ek cage -- <command>`: runs a command, usually a coding agent, in a
//! container that can reach nothing but ek's proxy.
//!
//! Per repository, ek keeps:
//! - an internal network `ek-net-<id>`, with no route to the internet;
//! - an ordinary network `ek-out-<id>` that only the sidecar joins (some
//!   runtimes, like rootless Podman, cannot attach a container on their
//!   default network to a second one);
//! - a volume `ek-state-<id>` with the proxy's own copy of policy and ledger;
//! - while the cage runs, a sidecar `ek-proxy-<id>` on both networks. It
//!   holds the API key.
//!
//! The cage joins only the internal network. Its proxy settings point at the
//! sidecar, and its model API settings point at the sidecar's `/model/` path
//! with a placeholder key. If the runtime cannot make an internal network,
//! ek refuses to start rather than run an open cage.

use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// Runtimes in order of preference.
pub const RUNTIMES: &[&str] = &["wslc", "podman", "docker"];

/// The key the cage sees. Not a secret: the proxy replaces it.
pub const PLACEHOLDER_KEY: &str = "ek-cage-placeholder";

const PROXY_PORT: u16 = 8080;

/// Builds the sidecar image from the released crate when no image is given.
const PROXY_DOCKERFILE: &str = "\
FROM rust:1-slim AS build
ARG EK_VERSION
RUN cargo install ek --version \"=${EK_VERSION}\" --locked
FROM debian:stable-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates \\
    && rm -rf /var/lib/apt/lists/*
COPY --from=build /usr/local/cargo/bin/ek /usr/local/bin/ek
ENTRYPOINT [\"ek\", \"proxy\"]
";

/// Names of everything ek creates for one repository.
#[derive(Debug, PartialEq)]
pub struct Names {
    pub network: String,
    pub outside: String,
    pub volume: String,
    pub proxy: String,
    pub cage: String,
}

impl Names {
    pub fn for_repo(repo: &Path) -> Self {
        let mut h = DefaultHasher::new();
        repo.to_string_lossy().to_lowercase().hash(&mut h);
        let id = format!("{:08x}", h.finish() as u32);
        Self {
            network: format!("ek-net-{id}"),
            outside: format!("ek-out-{id}"),
            volume: format!("ek-state-{id}"),
            proxy: format!("ek-proxy-{id}"),
            cage: format!("ek-cage-{id}"),
        }
    }
}

/// Settings for one cage run.
pub struct Plan {
    pub runtime: String,
    pub repo: PathBuf,
    pub names: Names,
    pub proxy_image: String,
    pub cage_image: String,
    pub api_base: String,
    pub command: Vec<String>,
    pub interactive: bool,
    /// Hash of the approved policy; the proxy refuses everything once the
    /// repository's policy differs from it.
    pub policy_hash: String,
}

/// Arguments that start the sidecar on the outside network. It joins the
/// internal network right after.
pub fn proxy_args(p: &Plan) -> Vec<String> {
    let mut a: Vec<String> = vec![
        "run".into(),
        "-d".into(),
        "--name".into(),
        p.names.proxy.clone(),
        "--network".into(),
        p.names.outside.clone(),
    ];
    a.extend(volume(&p.repo.to_string_lossy(), "/repo"));
    a.extend(volume(&p.names.volume, "/state"));
    // The key is inherited from ek's environment by name, so it never
    // appears on a command line.
    a.extend(["-e".into(), "EK_API_KEY".into()]);
    for (k, v) in [
        ("EK_API_BASE", p.api_base.as_str()),
        ("EK_REPO", "/repo"),
        ("EK_STATE", "/state"),
        ("EK_POLICY_HASH", p.policy_hash.as_str()),
    ] {
        a.extend(["-e".into(), format!("{k}={v}")]);
    }
    a.push(p.proxy_image.clone());
    a
}

/// Environment of the cage: everything goes through the sidecar.
pub fn cage_env(names: &Names) -> Vec<(String, String)> {
    let proxy = format!("http://{}:{PROXY_PORT}", names.proxy);
    let model = format!("{proxy}{}", crate::proxy::MODEL_PREFIX);
    let mut env = Vec::new();
    for k in ["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy"] {
        env.push((k.to_string(), proxy.clone()));
    }
    for k in ["NO_PROXY", "no_proxy"] {
        env.push((k.to_string(), names.proxy.clone()));
    }
    for (k, v) in [
        ("OPENAI_BASE_URL", model.as_str()),
        ("OPENAI_API_BASE", model.as_str()),
        ("ANTHROPIC_BASE_URL", model.as_str()),
        ("EK_API_BASE", model.as_str()),
        ("OPENAI_API_KEY", PLACEHOLDER_KEY),
        ("ANTHROPIC_API_KEY", PLACEHOLDER_KEY),
        ("EK_API_KEY", PLACEHOLDER_KEY),
        ("EK_CAGE", "1"),
    ] {
        env.push((k.to_string(), v.to_string()));
    }
    env
}

/// Arguments that run the command in the cage.
pub fn cage_args(p: &Plan) -> Vec<String> {
    let mut a: Vec<String> = vec![
        "run".into(),
        "--rm".into(),
        "--name".into(),
        p.names.cage.clone(),
    ];
    if p.interactive {
        a.push("-it".into());
    }
    a.extend(["--network".into(), p.names.network.clone()]);
    a.extend(volume(&p.repo.to_string_lossy(), "/work"));
    a.extend(["-w".into(), "/work".into()]);
    for (k, v) in cage_env(&p.names) {
        a.extend(["-e".into(), format!("{k}={v}")]);
    }
    if let Ok(model) = std::env::var("EK_MODEL") {
        a.extend(["-e".into(), format!("EK_MODEL={model}")]);
    }
    a.push(p.cage_image.clone());
    a.extend(p.command.iter().cloned());
    a
}

fn volume(from: &str, to: &str) -> [String; 2] {
    ["-v".into(), format!("{from}:{to}")]
}

/// Absolute repository path in a form container runtimes accept
/// (no `\\?\` prefix on Windows).
pub fn host_path(path: &Path) -> Result<PathBuf, String> {
    let abs = fs::canonicalize(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let s = abs.to_string_lossy();
    Ok(PathBuf::from(s.strip_prefix(r"\\?\").unwrap_or(&s)))
}

fn ek_value(root: &Path, key: &str) -> Option<String> {
    let text = fs::read_to_string(root.join(".ek/ek.toml")).ok()?;
    crate::cost::value(&text, None, key).filter(|v| !v.is_empty())
}

fn works(bin: &str, args: &[&str]) -> bool {
    Command::new(bin)
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn run(bin: &str, args: &[String]) -> Result<(), String> {
    let out = Command::new(bin)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("{bin}: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!(
            "{bin} {}: {}",
            args.first().map(String::as_str).unwrap_or(""),
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

/// The first runtime in `RUNTIMES` (or `EK_RUNTIME`) that answers.
pub fn find_runtime() -> Result<String, String> {
    if let Ok(rt) = std::env::var("EK_RUNTIME") {
        return Ok(rt);
    }
    RUNTIMES
        .iter()
        .find(|rt| works(rt, &["--version"]))
        .map(|rt| rt.to_string())
        .ok_or_else(|| {
            "no container runtime found: install WSL containers (wslc), Podman or Docker".into()
        })
}

fn ensure_network(rt: &str, name: &str, internal: bool) -> Result<(), String> {
    if works(rt, &["network", "inspect", name]) {
        return Ok(());
    }
    let mut args: Vec<String> = vec!["network".into(), "create".into()];
    if internal {
        args.push("--internal".into());
    }
    args.push(name.into());
    run(rt, &args).map_err(|e| {
        if internal {
            format!("{rt} cannot create an internal network, so ek will not open the cage: {e}")
        } else {
            e
        }
    })
}

fn ensure_volume(rt: &str, name: &str) -> Result<(), String> {
    if works(rt, &["volume", "inspect", name]) {
        return Ok(());
    }
    run(rt, &["volume".into(), "create".into(), name.into()])
}

fn ensure_proxy_image(rt: &str) -> Result<String, String> {
    if let Ok(image) = std::env::var("EK_PROXY_IMAGE") {
        return Ok(image);
    }
    let version = env!("CARGO_PKG_VERSION");
    let tag = format!("ek-proxy:{version}");
    if works(rt, &["image", "inspect", &tag]) {
        return Ok(tag);
    }
    eprintln!("Building the proxy image {tag} (once per ek version, a few minutes)...");
    let dir = std::env::temp_dir().join(format!("ek-proxy-build-{version}"));
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    fs::write(dir.join("Dockerfile"), PROXY_DOCKERFILE).map_err(|e| e.to_string())?;
    let status = Command::new(rt)
        .args(["build", "-t", &tag, "--build-arg"])
        .arg(format!("EK_VERSION={version}"))
        .arg(&dir)
        .status()
        .map_err(|e| format!("{rt} build: {e}"))?;
    if !status.success() {
        return Err(format!("{rt} build of {tag} failed"));
    }
    Ok(tag)
}

fn wait_for_proxy(rt: &str, name: &str) -> Result<(), String> {
    for _ in 0..60 {
        let out = Command::new(rt).args(["logs", name]).output();
        if let Ok(o) = out {
            let text = format!(
                "{}{}",
                String::from_utf8_lossy(&o.stdout),
                String::from_utf8_lossy(&o.stderr)
            );
            if text.contains("listening") {
                return Ok(());
            }
            if text.contains("EK_API_KEY is not set") || text.contains("error") {
                return Err(format!("the proxy did not start: {}", text.trim()));
            }
        }
        thread::sleep(Duration::from_millis(500));
    }
    Err("the proxy did not start within 30 seconds".into())
}

/// Runs `command` in the cage and returns its exit code.
pub fn run_cage(root: &Path, command: Vec<String>) -> Result<i32, String> {
    if command.is_empty() {
        return Err("usage: ek cage -- <command> [args]".into());
    }
    if !root.join(".ek").is_dir() {
        return Err("no .ek/ here. Run 'ek init' first.".into());
    }
    if std::env::var("EK_API_KEY").is_err() {
        return Err("EK_API_KEY is not set: the proxy needs it to call the model".into());
    }
    let policy_hash = crate::policy::check(root)?;
    let repo = host_path(root)?;
    let runtime = find_runtime()?;
    let names = Names::for_repo(&repo);
    ensure_network(&runtime, &names.network, true)?;
    ensure_network(&runtime, &names.outside, false)?;
    ensure_volume(&runtime, &names.volume)?;
    let plan = Plan {
        proxy_image: ensure_proxy_image(&runtime)?,
        cage_image: ek_value(root, "cage_image").unwrap_or_else(|| "debian:stable-slim".into()),
        api_base: std::env::var("EK_API_BASE")
            .unwrap_or_else(|_| "https://openrouter.ai/api/v1".into()),
        interactive: std::io::stdin().is_terminal(),
        policy_hash,
        runtime,
        repo,
        names,
        command,
    };
    let rt = plan.runtime.as_str();

    let _ = run(rt, &["rm".into(), "-f".into(), plan.names.cage.clone()]);
    let _ = run(rt, &["rm".into(), "-f".into(), plan.names.proxy.clone()]);
    run(rt, &proxy_args(&plan))?;
    let started = (|| {
        run(
            rt,
            &[
                "network".into(),
                "connect".into(),
                plan.names.network.clone(),
                plan.names.proxy.clone(),
            ],
        )?;
        wait_for_proxy(rt, &plan.names.proxy)
    })();
    let result = started.and_then(|()| {
        eprintln!(
            "ek cage: {} on {} (network {})",
            plan.cage_image, rt, plan.names.network
        );
        let done = Arc::new(AtomicBool::new(false));
        let watcher = watch_policy(root, &plan, Arc::clone(&done));
        let status = Command::new(rt)
            .args(cage_args(&plan))
            .status()
            .map(|s| s.code().unwrap_or(1))
            .map_err(|e| format!("{rt} run: {e}"));
        done.store(true, Ordering::SeqCst);
        match watcher.join() {
            Ok(Some(stopped)) => Err(stopped),
            _ => status,
        }
    });
    let _ = run(rt, &["rm".into(), "-f".into(), plan.names.proxy.clone()]);
    result
}

/// While the cage runs, checks the policy every second. On a change it stops
/// the cage and the proxy, opens the question, and returns why.
fn watch_policy(root: &Path, plan: &Plan, done: Arc<AtomicBool>) -> JoinHandle<Option<String>> {
    let root = root.to_path_buf();
    let rt = plan.runtime.clone();
    let approved = plan.policy_hash.clone();
    let containers = [plan.names.cage.clone(), plan.names.proxy.clone()];
    thread::spawn(move || {
        while !done.load(Ordering::SeqCst) {
            if crate::policy::current_hash(&root).ok().as_ref() != Some(&approved) {
                for name in &containers {
                    let _ = run(&rt, &["rm".into(), "-f".into(), name.clone()]);
                }
                let id = crate::policy::open_question(&root).unwrap_or_else(|e| e);
                return Some(format!(
                    ".ek/policy.toml changed while the cage ran, so ek stopped it. \
                     Review the change and run 'ek policy approve' (question {id})."
                ));
            }
            thread::sleep(Duration::from_secs(1));
        }
        None
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan() -> Plan {
        Plan {
            runtime: "docker".into(),
            repo: PathBuf::from("/home/me/proj"),
            names: Names::for_repo(Path::new("/home/me/proj")),
            proxy_image: "ek-proxy:test".into(),
            cage_image: "debian:stable-slim".into(),
            api_base: "https://api.deepseek.com".into(),
            command: vec!["opencode".into(), "run".into()],
            interactive: false,
            policy_hash: "abc123".into(),
        }
    }

    #[test]
    fn names_are_stable_per_repository() {
        let a = Names::for_repo(Path::new("/home/me/proj"));
        assert_eq!(a, Names::for_repo(Path::new("/HOME/me/proj")));
        assert_ne!(a, Names::for_repo(Path::new("/home/me/other")));
        assert!(a.network.starts_with("ek-net-") && a.proxy.starts_with("ek-proxy-"));
    }

    #[test]
    fn the_key_never_appears_in_arguments() {
        // SAFETY: tests in this module do not read EK_API_KEY concurrently.
        unsafe { std::env::set_var("EK_API_KEY", "sk-very-secret") };
        let p = plan();
        let all = [proxy_args(&p), cage_args(&p)].concat().join(" ");
        assert!(!all.contains("sk-very-secret"));
        assert!(proxy_args(&p).windows(2).any(|w| w == ["-e", "EK_API_KEY"]));
        assert!(cage_args(&p).contains(&format!("EK_API_KEY={PLACEHOLDER_KEY}")));
    }

    #[test]
    fn the_cage_joins_only_the_internal_network() {
        let p = plan();
        let args = cage_args(&p);
        let nets: Vec<&String> = args
            .windows(2)
            .filter(|w| w[0] == "--network")
            .map(|w| &w[1])
            .collect();
        assert_eq!(nets, vec![&p.names.network]);
        let proxy = proxy_args(&p);
        let proxy_nets: Vec<&String> = proxy
            .windows(2)
            .filter(|w| w[0] == "--network")
            .map(|w| &w[1])
            .collect();
        assert_eq!(proxy_nets, vec![&p.names.outside]);
        assert_eq!(args[args.len() - 2..], ["opencode", "run"]);
    }

    #[test]
    fn the_cage_talks_to_the_model_through_the_proxy() {
        let names = plan().names;
        let env = cage_env(&names);
        let get = |k: &str| env.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
        let proxy = format!("http://{}:8080", names.proxy);
        assert_eq!(get("HTTPS_PROXY"), Some(proxy.clone()));
        assert_eq!(get("OPENAI_BASE_URL"), Some(format!("{proxy}/model")));
        assert_eq!(get("NO_PROXY"), Some(names.proxy.clone()));
    }

    #[test]
    fn windows_paths_lose_the_verbatim_prefix() {
        let d = crate::questions::tests::temp_dir("hostpath");
        let p = host_path(&d).unwrap();
        assert!(!p.to_string_lossy().starts_with(r"\\?\"));
        assert!(p.is_absolute());
    }
}
