//! The cage's only door to the outside, run by `ek proxy` in the sidecar.
//!
//! One port, two jobs:
//!
//! - **Model proxy.** Requests under `/model/` go to the real model API
//!   (`EK_API_BASE`) with the real key (`EK_API_KEY`) added here. The cage
//!   never sees the key. Before each call the cost brake runs; after it, the
//!   tokens go to `.ek/ledger.csv`, also for streamed responses.
//! - **Allowlist tunnel.** `CONNECT host:port` (what `HTTPS_PROXY` clients
//!   send) opens a tunnel only to hosts in `[network] allow` of
//!   `.ek/policy.toml`. Everything else is refused.
//!
//! The cage can write to the repository, so the proxy does not trust the
//! repository's policy or ledger while it runs. At start it copies them into
//! its own state directory, which the cage cannot see, and decides from that
//! copy. Calls are also appended to the repository ledger, for people to read.

use crate::cost::{self, Usage};
use serde_json::Value;
use std::fs;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Purpose recorded in the ledger for calls made from the cage.
pub const PURPOSE: &str = "agent";

/// Path prefix of the model proxy.
pub const MODEL_PREFIX: &str = "/model";

const MAX_BODY: usize = 32 * 1024 * 1024;

pub struct Config {
    /// Repository root, mounted in the sidecar.
    pub root: PathBuf,
    /// The proxy's own copy of policy, prices and ledger, out of the cage's reach.
    pub state: PathBuf,
    /// Real model API base, e.g. `https://api.deepseek.com`.
    pub upstream: String,
    /// Real API key. Lives only in the sidecar.
    pub key: String,
    /// Hash of the approved policy. When the repository's policy stops
    /// matching it, the proxy refuses every request.
    pub approved_policy: Option<String>,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let key = std::env::var("EK_API_KEY").map_err(|_| "EK_API_KEY is not set")?;
        let upstream = std::env::var("EK_API_BASE")
            .unwrap_or_else(|_| "https://openrouter.ai/api/v1".into())
            .trim_end_matches('/')
            .to_string();
        let root = PathBuf::from(std::env::var("EK_REPO").unwrap_or_else(|_| ".".into()));
        let state = std::env::var("EK_STATE")
            .map(PathBuf::from)
            .unwrap_or_else(|_| root.clone());
        let approved_policy = std::env::var("EK_POLICY_HASH")
            .ok()
            .filter(|h| !h.is_empty());
        Ok(Self {
            root,
            state,
            upstream,
            key,
            approved_policy,
        })
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Copies the policy and prices (always) and the ledger (only the first
/// time) from the repository into the proxy's state directory.
pub fn snapshot(config: &Config) -> Result<(), String> {
    if config.state == config.root {
        return Ok(());
    }
    let to = config.state.join(".ek");
    fs::create_dir_all(&to).map_err(|e| format!("{}: {e}", to.display()))?;
    for file in ["policy.toml", "ek.toml", "ledger.csv"] {
        let from = config.root.join(".ek").join(file);
        let dest = to.join(file);
        if file == "ledger.csv" && dest.exists() {
            continue;
        }
        if from.exists() {
            fs::copy(&from, &dest).map_err(|e| format!("{}: {e}", from.display()))?;
        } else if file != "ledger.csv" {
            let _ = fs::remove_file(&dest);
        }
    }
    Ok(())
}

/// Serves forever on `addr` (e.g. `0.0.0.0:8080`).
pub fn serve(addr: &str, config: Config) -> Result<(), String> {
    snapshot(&config)?;
    let listener = TcpListener::bind(addr).map_err(|e| format!("bind {addr}: {e}"))?;
    eprintln!(
        "ek proxy listening on {addr}, model API {}",
        config.upstream
    );
    serve_on(listener, Arc::new(config));
    Ok(())
}

pub fn serve_on(listener: TcpListener, config: Arc<Config>) {
    for stream in listener.incoming().flatten() {
        let config = Arc::clone(&config);
        thread::spawn(move || {
            if let Err(e) = handle(stream, &config) {
                eprintln!("ek proxy: {e}");
            }
        });
    }
}

struct Request {
    method: String,
    target: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Request {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

fn read_request(reader: &mut BufReader<TcpStream>) -> Result<Request, String> {
    let mut line = String::new();
    reader.read_line(&mut line).map_err(|e| e.to_string())?;
    let mut parts = line.split_whitespace();
    let (Some(method), Some(target)) = (parts.next(), parts.next()) else {
        return Err(format!("bad request line: {line:?}"));
    };
    let (method, target) = (method.to_string(), target.to_string());
    let mut headers = Vec::new();
    loop {
        let mut h = String::new();
        reader.read_line(&mut h).map_err(|e| e.to_string())?;
        let h = h.trim_end();
        if h.is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            headers.push((k.trim().to_string(), v.trim().to_string()));
        }
    }
    let mut req = Request {
        method,
        target,
        headers,
        body: Vec::new(),
    };
    if req
        .header("transfer-encoding")
        .is_some_and(|v| v.to_ascii_lowercase().contains("chunked"))
    {
        return Err("chunked request bodies are not supported".into());
    }
    let len: usize = req
        .header("content-length")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    if len > MAX_BODY {
        return Err("request body too large".into());
    }
    req.body = vec![0; len];
    reader
        .read_exact(&mut req.body)
        .map_err(|e| e.to_string())?;
    Ok(req)
}

fn respond(stream: &mut TcpStream, status: u16, reason: &str, message: &str) -> io::Result<()> {
    let body = serde_json::json!({"error": {"type": "ek_proxy", "message": message}}).to_string();
    write!(
        stream,
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

fn handle(stream: TcpStream, config: &Config) -> Result<(), String> {
    let mut reader = BufReader::new(stream.try_clone().map_err(|e| e.to_string())?);
    let mut out = stream;
    let req = match read_request(&mut reader) {
        Ok(r) => r,
        Err(e) => {
            let _ = respond(&mut out, 400, "Bad Request", &e);
            return Err(e);
        }
    };
    if let Some(approved) = &config.approved_policy
        && crate::policy::current_hash(&config.root).ok().as_ref() != Some(approved)
    {
        let msg = ".ek/policy.toml changed without approval: ek proxy refuses every request \
                   until a human runs 'ek policy approve'";
        respond(&mut out, 403, "Forbidden", msg).map_err(|e| e.to_string())?;
        return Err(msg.into());
    }
    if req.method.eq_ignore_ascii_case("CONNECT") {
        tunnel(req, reader, out, config)
    } else if req.target.starts_with(&format!("{MODEL_PREFIX}/")) {
        model(req, out, config)
    } else {
        let msg = format!(
            "ek proxy only serves {MODEL_PREFIX}/... and CONNECT to allowed hosts; refused {} {}",
            req.method, req.target
        );
        respond(&mut out, 403, "Forbidden", &msg).map_err(|e| e.to_string())?;
        Err(msg)
    }
}

// ---------------------------------------------------------------- allowlist

/// Hosts from `[network] allow` in `.ek/policy.toml`.
pub fn allowed_hosts(root: &Path) -> Vec<String> {
    let text = fs::read_to_string(root.join(".ek/policy.toml")).unwrap_or_default();
    cost::list(&text, Some("network"), "allow")
}

/// `example.com` allows exactly that host; `*.example.com` allows its subdomains.
pub fn host_allowed(host: &str, allow: &[String]) -> bool {
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    allow.iter().any(|a| {
        let a = a.to_ascii_lowercase();
        match a.strip_prefix("*.") {
            Some(domain) => host.ends_with(&format!(".{domain}")),
            None => host == a,
        }
    })
}

fn tunnel(
    req: Request,
    reader: BufReader<TcpStream>,
    mut out: TcpStream,
    config: &Config,
) -> Result<(), String> {
    let (host, port) = match req.target.rsplit_once(':') {
        Some((h, p)) => (h.trim_matches(['[', ']']).to_string(), p.to_string()),
        None => (req.target.clone(), "443".to_string()),
    };
    if port != "443" || !host_allowed(&host, &allowed_hosts(&config.state)) {
        let msg = format!(
            "{host}:{port} is not allowed by [network] allow in .ek/policy.toml (only port 443)"
        );
        respond(&mut out, 403, "Forbidden", &msg).map_err(|e| e.to_string())?;
        return Err(msg);
    }
    let upstream = TcpStream::connect((host.as_str(), 443)).map_err(|e| {
        let _ = respond(&mut out, 502, "Bad Gateway", &e.to_string());
        format!("connect {host}: {e}")
    })?;
    out.write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")
        .map_err(|e| e.to_string())?;
    // Bytes the client already sent after the CONNECT header.
    let pending = reader.buffer().to_vec();
    let mut up_write = upstream.try_clone().map_err(|e| e.to_string())?;
    up_write.write_all(&pending).map_err(|e| e.to_string())?;
    let mut client_read = reader.into_inner();
    let to_upstream = thread::spawn(move || {
        let _ = io::copy(&mut client_read, &mut up_write);
        let _ = up_write.shutdown(Shutdown::Write);
    });
    let mut up_read = upstream;
    let _ = io::copy(&mut up_read, &mut out);
    let _ = out.shutdown(Shutdown::Write);
    let _ = to_upstream.join();
    Ok(())
}

// ---------------------------------------------------------------- model

/// For streamed OpenAI-style chat completions, asks the API to report usage
/// in the last chunk, so the ledger can count streamed calls too.
pub fn ensure_stream_usage(path: &str, body: &[u8]) -> Vec<u8> {
    if !path.ends_with("/chat/completions") {
        return body.to_vec();
    }
    let Ok(mut v) = serde_json::from_slice::<Value>(body) else {
        return body.to_vec();
    };
    if v["stream"] != Value::Bool(true) {
        return body.to_vec();
    }
    v["stream_options"]["include_usage"] = Value::Bool(true);
    serde_json::to_vec(&v).unwrap_or_else(|_| body.to_vec())
}

/// Takes token counts from one response object or stream event, in the
/// OpenAI (`prompt_tokens`) or Anthropic (`input_tokens`) shape.
pub fn absorb(usage: &mut Usage, v: &Value) {
    for u in [&v["usage"], &v["message"]["usage"]] {
        if !u.is_object() {
            continue;
        }
        let n = |k: &str| u[k].as_u64().unwrap_or(0);
        let input = n("prompt_tokens").max(
            n("input_tokens") + n("cache_read_input_tokens") + n("cache_creation_input_tokens"),
        );
        let output = n("completion_tokens").max(n("output_tokens"));
        usage.input_tokens = usage.input_tokens.max(input);
        usage.output_tokens = usage.output_tokens.max(output);
        if let Some(c) = u["cost"].as_f64() {
            usage.reported_cost = Some(c);
        }
    }
}

/// Collects usage while a response body streams through.
#[derive(Default)]
pub struct Meter {
    pub usage: Usage,
    line: Vec<u8>,
    whole: Vec<u8>,
}

impl Meter {
    pub fn feed(&mut self, chunk: &[u8]) {
        if self.whole.len() < MAX_BODY {
            self.whole.extend_from_slice(chunk);
        }
        for &b in chunk {
            if b == b'\n' {
                let line = std::mem::take(&mut self.line);
                let line = String::from_utf8_lossy(&line);
                if let Some(data) = line.trim().strip_prefix("data:")
                    && let Ok(v) = serde_json::from_str::<Value>(data.trim())
                {
                    absorb(&mut self.usage, &v);
                }
            } else {
                self.line.push(b);
            }
        }
    }

    /// For a plain (not streamed) JSON response.
    pub fn finish(&mut self) {
        if let Ok(v) = serde_json::from_slice::<Value>(&self.whole) {
            absorb(&mut self.usage, &v);
        }
    }
}

const DROP_REQUEST: &[&str] = &[
    "host",
    "connection",
    "content-length",
    "transfer-encoding",
    "authorization",
    "x-api-key",
    "accept-encoding",
    "proxy-authorization",
    "proxy-connection",
    "keep-alive",
    "upgrade",
];

const DROP_RESPONSE: &[&str] = &[
    "connection",
    "content-length",
    "transfer-encoding",
    "keep-alive",
    "content-encoding",
];

fn model(req: Request, mut out: TcpStream, config: &Config) -> Result<(), String> {
    let at = now();
    if let Err(e) = cost::check(&config.state, PURPOSE, at) {
        respond(&mut out, 429, "Too Many Requests", &e).map_err(|e| e.to_string())?;
        return Err(e);
    }
    let path = &req.target[MODEL_PREFIX.len()..];
    let body = ensure_stream_usage(path, &req.body);
    let model_name = serde_json::from_slice::<Value>(&body)
        .ok()
        .and_then(|v| v["model"].as_str().map(str::to_string))
        .unwrap_or_else(|| "unknown".into());

    let mut builder = ureq::http::Request::builder()
        .method(req.method.as_str())
        .uri(format!("{}{path}", config.upstream));
    for (k, v) in &req.headers {
        if !DROP_REQUEST.contains(&k.to_ascii_lowercase().as_str()) {
            builder = builder.header(k, v);
        }
    }
    // Anthropic-style clients send x-api-key; the rest use a bearer token.
    builder = if req.header("x-api-key").is_some() {
        builder.header("x-api-key", &config.key)
    } else {
        builder.header("authorization", format!("Bearer {}", config.key))
    };
    let upstream_req = builder.body(body).map_err(|e| e.to_string())?;

    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(600)))
        .build()
        .into();
    let resp = match agent.run(upstream_req) {
        Ok(r) => r,
        Err(e) => {
            let msg = format!("model API: {e}");
            respond(&mut out, 502, "Bad Gateway", &msg).map_err(|e| e.to_string())?;
            return Err(msg);
        }
    };
    let status = resp.status();
    let mut head = format!(
        "HTTP/1.1 {} {}\r\n",
        status.as_u16(),
        status.canonical_reason().unwrap_or("")
    );
    for (k, v) in resp.headers() {
        if !DROP_RESPONSE.contains(&k.as_str()) {
            head.push_str(&format!("{k}: {}\r\n", v.to_str().unwrap_or("")));
        }
    }
    head.push_str("Connection: close\r\n\r\n");
    out.write_all(head.as_bytes()).map_err(|e| e.to_string())?;

    let mut meter = Meter::default();
    let mut body = resp.into_body().into_reader();
    let mut buf = [0u8; 16 * 1024];
    let mut client_gone = false;
    loop {
        let n = match body.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) => {
                eprintln!("ek proxy: reading model response: {e}");
                break;
            }
        };
        meter.feed(&buf[..n]);
        if !client_gone && (out.write_all(&buf[..n]).is_err() || out.flush().is_err()) {
            // Keep reading so the call is still counted.
            client_gone = true;
        }
    }
    meter.finish();
    // Record before closing, so the call is in the ledger by the time the
    // client sees the end of the response.
    let recorded = if status.is_success() {
        cost::record(&config.state, PURPOSE, &model_name, &meter.usage, at).and_then(|_| {
            if config.root == config.state {
                Ok(())
            } else {
                cost::record(&config.root, PURPOSE, &model_name, &meter.usage, at).map(|_| ())
            }
        })
    } else {
        Ok(())
    };
    let _ = out.shutdown(Shutdown::Write);
    recorded
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn allowlist_matches_hosts_and_wildcards() {
        let allow = vec!["crates.io".to_string(), "*.github.com".to_string()];
        assert!(host_allowed("crates.io", &allow));
        assert!(host_allowed("CRATES.IO.", &allow));
        assert!(!host_allowed("evil-crates.io", &allow));
        assert!(!host_allowed("static.crates.io", &allow));
        assert!(host_allowed("api.github.com", &allow));
        assert!(!host_allowed("github.com", &allow));
        assert!(!host_allowed("notgithub.com", &allow));
    }

    #[test]
    fn asks_for_usage_in_streamed_chat_completions() {
        let body = br#"{"model":"m","stream":true,"messages":[]}"#;
        let v: Value =
            serde_json::from_slice(&ensure_stream_usage("/v1/chat/completions", body)).unwrap();
        assert_eq!(v["stream_options"]["include_usage"], Value::Bool(true));
        let plain = br#"{"model":"m","messages":[]}"#;
        assert_eq!(ensure_stream_usage("/v1/chat/completions", plain), plain);
        assert_eq!(ensure_stream_usage("/v1/messages", body), body);
    }

    #[test]
    fn meters_openai_and_anthropic_streams() {
        let mut m = Meter::default();
        m.feed(
            b"data: {\"choices\":[]}\n\ndata: {\"choices\":[],\"usage\":{\"prompt_tokens\":120,",
        );
        m.feed(b"\"completion_tokens\":30}}\n\ndata: [DONE]\n\n");
        m.finish();
        assert_eq!((m.usage.input_tokens, m.usage.output_tokens), (120, 30));

        let mut a = Meter::default();
        a.feed(b"event: message_start\ndata: {\"type\":\"message_start\",\"message\":{\"usage\":{\"input_tokens\":50,\"cache_read_input_tokens\":10,\"output_tokens\":1}}}\n\n");
        a.feed(b"event: message_delta\ndata: {\"type\":\"message_delta\",\"usage\":{\"output_tokens\":42}}\n\n");
        a.finish();
        assert_eq!((a.usage.input_tokens, a.usage.output_tokens), (60, 42));
    }

    #[test]
    fn meters_plain_json_with_reported_cost() {
        let mut m = Meter::default();
        m.feed(br#"{"choices":[],"usage":{"prompt_tokens":7,"completion_tokens":3,"cost":0.01}}"#);
        m.finish();
        assert_eq!(m.usage.reported_cost, Some(0.01));
        assert_eq!(m.usage.input_tokens, 7);
    }

    // ------------------------------------------------ end to end, on loopback

    /// A fake model API that records the headers it got and streams a reply.
    fn fake_upstream(seen: Arc<Mutex<Vec<String>>>) -> String {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        thread::spawn(move || {
            for s in l.incoming().flatten() {
                let mut r = BufReader::new(s.try_clone().unwrap());
                let req = read_request(&mut r).unwrap();
                seen.lock().unwrap().push(format!(
                    "{} {} auth={} body={}",
                    req.method,
                    req.target,
                    req.header("authorization").unwrap_or("-"),
                    String::from_utf8_lossy(&req.body)
                ));
                let body = "data: {\"choices\":[{\"delta\":{\"content\":\"hi\"}}]}\n\n\
                            data: {\"choices\":[],\"usage\":{\"prompt_tokens\":1000000,\"completion_tokens\":0}}\n\n\
                            data: [DONE]\n\n";
                let mut s = s;
                write!(
                    s,
                    "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
            }
        });
        format!("http://{addr}")
    }

    fn start_proxy(root: &Path, upstream: String) -> String {
        start_proxy_with(root, upstream, None)
    }

    fn start_proxy_with(root: &Path, upstream: String, approved: Option<String>) -> String {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap().to_string();
        let config = Arc::new(Config {
            root: root.to_path_buf(),
            state: root.to_path_buf(),
            upstream,
            key: "real-key".into(),
            approved_policy: approved,
        });
        thread::spawn(move || serve_on(l, config));
        addr
    }

    fn raw(addr: &str, request: &str) -> String {
        let mut s = TcpStream::connect(addr).unwrap();
        s.write_all(request.as_bytes()).unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        out
    }

    fn cage_repo(name: &str, policy: &str) -> PathBuf {
        let d = crate::questions::tests::temp_dir(name);
        fs::create_dir_all(d.join(".ek")).unwrap();
        fs::write(d.join(".ek/policy.toml"), policy).unwrap();
        fs::write(
            d.join(".ek/ek.toml"),
            "price_input_per_mtok = 1.0\nprice_output_per_mtok = 2.0\n",
        )
        .unwrap();
        d
    }

    #[test]
    fn model_calls_get_the_key_are_metered_and_braked() {
        let d = cage_repo("proxy-model", "[cost]\ncap_per_day = 1.5\n");
        let seen = Arc::new(Mutex::new(Vec::new()));
        let addr = start_proxy(&d, fake_upstream(Arc::clone(&seen)));
        let body = r#"{"model":"m1","stream":true,"messages":[]}"#;
        let req = format!(
            "POST /model/v1/chat/completions HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer fake\r\n\
             Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );

        let first = raw(&addr, &req);
        assert!(first.starts_with("HTTP/1.1 200"), "{first}");
        assert!(first.contains("\"content\":\"hi\""));
        let got = seen.lock().unwrap()[0].clone();
        assert!(
            got.starts_with("POST /v1/chat/completions auth=Bearer real-key"),
            "{got}"
        );
        assert!(got.contains("include_usage"), "{got}");
        let ledger = fs::read_to_string(d.join(".ek/ledger.csv")).unwrap();
        assert!(ledger.contains(",agent,m1,1000000,0,1.000000"), "{ledger}");

        // 1 USD spent; one more call reaches 2 USD, over the 1.5 cap.
        assert!(raw(&addr, &req).starts_with("HTTP/1.1 200"));
        let third = raw(&addr, &req);
        assert!(third.starts_with("HTTP/1.1 429"), "{third}");
        assert_eq!(
            seen.lock().unwrap().len(),
            2,
            "braked call must not reach the API"
        );
    }

    #[test]
    fn no_cap_means_no_agent_calls() {
        let d = cage_repo("proxy-nocap", "[cost]\ncap_per_day = 0\n");
        let seen = Arc::new(Mutex::new(Vec::new()));
        let addr = start_proxy(&d, fake_upstream(Arc::clone(&seen)));
        let resp = raw(
            &addr,
            "POST /model/v1/chat/completions HTTP/1.1\r\nContent-Length: 2\r\n\r\n{}",
        );
        assert!(resp.starts_with("HTTP/1.1 429"), "{resp}");
        assert!(seen.lock().unwrap().is_empty());
    }

    #[test]
    fn tunnels_only_to_allowed_hosts() {
        let d = cage_repo("proxy-tunnel", "[network]\nallow = [\"allowed.test\"]\n");
        let addr = start_proxy(&d, "http://127.0.0.1:1".into());
        let denied = raw(
            &addr,
            "CONNECT evil.test:443 HTTP/1.1\r\nHost: evil.test:443\r\n\r\n",
        );
        assert!(denied.starts_with("HTTP/1.1 403"), "{denied}");
        let port = raw(&addr, "CONNECT allowed.test:22 HTTP/1.1\r\n\r\n");
        assert!(port.starts_with("HTTP/1.1 403"), "{port}");
        let other = raw(&addr, "GET http://example.com/ HTTP/1.1\r\n\r\n");
        assert!(other.starts_with("HTTP/1.1 403"), "{other}");
    }

    #[test]
    fn an_unapproved_policy_change_stops_every_request() {
        let d = cage_repo(
            "proxy-policy",
            "[cost]\ncap_per_day = 1.5\n[network]\nallow = [\"allowed.test\"]\n",
        );
        let seen = Arc::new(Mutex::new(Vec::new()));
        let approved = crate::policy::current_hash(&d).unwrap();
        let addr = start_proxy_with(&d, fake_upstream(Arc::clone(&seen)), Some(approved));
        let body = r#"{"model":"m1","messages":[]}"#;
        let req = format!(
            "POST /model/v1/chat/completions HTTP/1.1\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        assert!(raw(&addr, &req).starts_with("HTTP/1.1 200"));
        // The cage edits the policy: the model and the tunnels are refused.
        fs::write(d.join(".ek/policy.toml"), "[cost]\ncap_per_day = 1000\n").unwrap();
        let model = raw(&addr, &req);
        assert!(model.starts_with("HTTP/1.1 403"), "{model}");
        assert!(model.contains("ek policy approve"), "{model}");
        let tunnel = raw(&addr, "CONNECT allowed.test:443 HTTP/1.1\r\n\r\n");
        assert!(tunnel.starts_with("HTTP/1.1 403"), "{tunnel}");
        assert_eq!(seen.lock().unwrap().len(), 1, "no call after the change");
    }

    #[test]
    fn decisions_come_from_the_snapshot_not_the_repository() {
        let repo = cage_repo("proxy-snap-repo", "[cost]\ncap_per_day = 1.5\n");
        let state = crate::questions::tests::temp_dir("proxy-snap-state");
        let config = Config {
            root: repo.clone(),
            state: state.clone(),
            upstream: String::new(),
            key: String::new(),
            approved_policy: None,
        };
        snapshot(&config).unwrap();
        // The cage rewrites the repository's policy and wipes its ledger...
        fs::write(repo.join(".ek/policy.toml"), "[cost]\ncap_per_day = 1000\n").unwrap();
        fs::write(repo.join(".ek/ledger.csv"), "").unwrap();
        // ...but the proxy still reads its own copy.
        assert_eq!(cost::read_caps(&state).per_day, Some(1.5));
        // A restart refreshes policy and prices but keeps the proxy's ledger.
        fs::write(
            state.join(".ek/ledger.csv"),
            "time,purpose,model,input_tokens,output_tokens,cost_usd\n1,agent,m,1,1,9\n",
        )
        .unwrap();
        snapshot(&config).unwrap();
        assert_eq!(cost::read_caps(&state).per_day, Some(1000.0));
        assert!(
            fs::read_to_string(state.join(".ek/ledger.csv"))
                .unwrap()
                .contains(",9")
        );
    }
}
