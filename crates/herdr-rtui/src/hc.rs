//! herdr-core (`hc`) adapter.
//!
//! VERIFIED against herdrdev/herdr-core master (2026-12-11, see README):
//! - `schema/hc.openrpc.json` + `schema/README.md`: JSON-RPC 2.0, one
//!   message per line in plain mode, over a Unix socket (or
//!   `hc connect` over stdin/stdout). Example in the schema README:
//!   `{"jsonrpc":"2.0","id":1,"method":"terminal.list","params":{}}`
//!   -> `{"result":{"terminals":[...],"hidden_finished":0,"machines":[]}}`
//! - Methods include `terminal.list`, `machine.list`, `hello`,
//!   `rpc.discover`, `network.status`, `network.invite.create`, …
//!   (47 methods). There is NO `agents.list`/`spaces.list` RPC;
//!   `agents()`/`spaces()`/`terminals()` are herdr-app *mod* APIs
//!   (`api/herdr.d.ts`), not hc RPC methods.
//! - Socket: `$HC_SOCKET` overrides; else `$XDG_RUNTIME_DIR/herdr-core/
//!   <session>.sock`, else `/run/user/<uid>/herdr-core/…`, else the
//!   session state dir `~/.local/state/herdr-core/<session>/`.
//!   Session from `$HC_SESSION`, default `default` (docs/security.md).
//!
//! UNVERIFIED: the exact field names inside each `terminals[]` entry
//! (not exercised against a live hc here). So entries are decoded
//! defensively: common name/id/status-shaped fields if present, else
//! a compact JSON dump. Nothing here invents an RPC method.

use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct Entry {
    pub label: String,
    pub detail: String,
}

#[derive(Debug, Clone)]
pub struct Snapshot {
    /// "hc connected (socket path)" or "demo (no hc socket found)".
    pub source: String,
    pub live: bool,
    pub terminals: Vec<Entry>,
    pub machines: Vec<Entry>,
}

pub fn socket_candidates() -> Vec<PathBuf> {
    let session = std::env::var("HC_SESSION").unwrap_or_else(|_| "default".into());
    let mut out = Vec::new();
    if let Ok(p) = std::env::var("HC_SOCKET") {
        out.push(PathBuf::from(p));
    }
    if let Ok(x) = std::env::var("XDG_RUNTIME_DIR") {
        out.push(PathBuf::from(x).join("herdr-core").join(format!("{session}.sock")));
    }
    // /run/user/<uid> without a libc dep: read it from /proc/self.
    if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
        if let Some(uid) = status
            .lines()
            .find(|l| l.starts_with("Uid:"))
            .and_then(|l| l.split_whitespace().nth(1))
        {
            out.push(
                PathBuf::from(format!("/run/user/{uid}"))
                    .join("herdr-core")
                    .join(format!("{session}.sock")),
            );
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        out.push(
            PathBuf::from(home)
                .join(".local/state/herdr-core")
                .join(&session)
                .join(format!("{session}.sock")),
        );
    }
    out
}

fn entry_from(v: &Value) -> Entry {
    let get = |keys: &[&str]| -> Option<String> {
        keys.iter().find_map(|k| match v.get(*k) {
            Some(Value::String(s)) if !s.is_empty() => Some(s.clone()),
            Some(Value::Number(n)) => Some(n.to_string()),
            _ => None,
        })
    };
    let label = get(&["name", "address", "id", "terminal", "title"])
        .unwrap_or_else(|| "terminal".into());
    let detail = get(&["status", "state", "program", "cwd", "machine"]).unwrap_or_else(|| {
        // Only dump raw JSON when we recognised nothing at all.
        if label == "terminal" {
            let s = v.to_string();
            if s.len() > 60 { format!("{}…", &s[..60]) } else { s }
        } else {
            String::new()
        }
    });
    Entry { label, detail }
}

#[cfg(unix)]
fn rpc_over_socket(path: &PathBuf) -> Result<(Vec<Entry>, Vec<Entry>), String> {
    use std::os::unix::net::UnixStream;
    let mut stream = UnixStream::connect(path).map_err(|e| e.to_string())?;
    stream
        .set_read_timeout(Some(Duration::from_millis(800)))
        .ok();
    let mut reader = BufReader::new(stream.try_clone().map_err(|e| e.to_string())?);
    let mut call = |id: u64, method: &str| -> Result<Value, String> {
        let req = json!({"jsonrpc":"2.0","id":id,"method":method,"params":{}});
        writeln!(stream, "{req}").map_err(|e| e.to_string())?;
        let mut line = String::new();
        reader.read_line(&mut line).map_err(|e| e.to_string())?;
        let v: Value = serde_json::from_str(&line).map_err(|e| e.to_string())?;
        if let Some(err) = v.get("error") {
            return Err(format!("{method}: {err}"));
        }
        Ok(v.get("result").cloned().unwrap_or(Value::Null))
    };
    let terms = call(1, "terminal.list")?;
    let terminals = terms
        .get("terminals")
        .and_then(Value::as_array)
        .map(|a| a.iter().map(entry_from).collect())
        .unwrap_or_default();
    // machine.list is best-effort; terminals are the MVP sidebar.
    let machines = call(2, "machine.list")
        .ok()
        .and_then(|r| {
            r.get("machines")
                .and_then(Value::as_array)
                .map(|a| a.iter().map(entry_from).collect::<Vec<_>>())
        })
        .unwrap_or_default();
    Ok((terminals, machines))
}

pub fn demo_snapshot(reason: &str) -> Snapshot {
    Snapshot {
        source: format!("demo data ({reason})"),
        live: false,
        terminals: vec![
            Entry { label: "t1 claude".into(), detail: "working (demo)".into() },
            Entry { label: "t2 codex".into(), detail: "blocked (demo)".into() },
            Entry { label: "t3 shell".into(), detail: "idle (demo)".into() },
        ],
        machines: vec![Entry { label: "this machine".into(), detail: "demo".into() }],
    }
}

/// Live hc if a socket answers, otherwise clearly-labelled demo data.
/// Never starts a server, never runs `hc` as a subprocess.
pub fn snapshot(force_demo: bool) -> Snapshot {
    if force_demo {
        return demo_snapshot("--demo");
    }
    #[cfg(unix)]
    for path in socket_candidates() {
        if path.exists() {
            match rpc_over_socket(&path) {
                Ok((terminals, machines)) => {
                    return Snapshot {
                        source: format!("hc connected ({})", path.display()),
                        live: true,
                        terminals,
                        machines,
                    };
                }
                Err(e) => return demo_snapshot(&format!("hc socket {} failed: {e}", path.display())),
            }
        }
    }
    demo_snapshot("no hc socket found")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_is_labelled_demo() {
        let s = demo_snapshot("test");
        assert!(!s.live);
        assert!(s.source.contains("demo"));
        assert_eq!(s.terminals.len(), 3);
    }

    #[test]
    fn entry_decoding_is_defensive() {
        let e = entry_from(&json!({"id":"t7","status":"working"}));
        assert_eq!(e.label, "t7");
        assert_eq!(e.detail, "working");
        let e2 = entry_from(&json!({"weird":true}));
        assert_eq!(e2.label, "terminal");
    }
}
