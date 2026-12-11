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
//! - PTY pane (verified 2026-12-11, schema + schema/README.md +
//!   docs/commands.md): `terminal.read {terminal, lines}` ->
//!   `{text, complete, how}` (screen + history as text);
//!   `terminal.send {terminal, text}` pastes text and presses
//!   Enter (waits for a person's draft / ~3 s of quiet; refuses a
//!   blocked program unless `force`) — it is NOT raw keystrokes,
//!   and neither is `terminal.keys` (named keys, ~3 s quiet).
//!   Raw streaming is `terminal.attach {terminal, cols, rows}` on
//!   a framed connection (`hello {framed:true}`, then
//!   `[channel u32 LE][kind u8][len u32 LE][payload]` frames;
//!   DATA = raw terminal bytes both ways, RESIZE/FOCUS/CREDIT/
//!   CLOSE control it). Rendering that stream needs a VT
//!   emulator, so this client polls `terminal.read` and submits
//!   whole lines with `terminal.send` instead — see README.
//!   `agents()`/`spaces()`/`terminals()` are herdr-app *mod* APIs
//!   (`api/herdr.d.ts`), not hc RPC methods.
//! - Socket: `$HC_SOCKET` overrides; else `$XDG_RUNTIME_DIR/herdr-core/
//!   <session>.sock`, else `/run/user/<uid>/herdr-core/…`, else the
//!   session state dir `~/.local/state/herdr-core/<session>/`.
//!   Session from `$HC_SESSION`, default `default` (docs/security.md).
//!
//! `terminals[]` entries are `Terminal` records in the schema
//! (`address` "t7", `name`, `status {state, ...}`, `state`, cols/
//! rows, …), but none of this has run against a live hc here, so
//! decoding stays defensive. Nothing here invents an RPC method.

use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct Entry {
    pub label: String,
    pub detail: String,
    /// Address for terminal.read/send ("t7", name, "machine/t7").
    pub address: String,
    /// Recent output lines for the PTY pane, oldest first.
    pub output: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Snapshot {
    /// "hc connected (socket path)" or "demo (no hc socket found)".
    pub source: String,
    pub live: bool,
    pub terminals: Vec<Entry>,
    pub machines: Vec<Entry>,
    /// Socket that answered, for terminal.read/send. None in demo.
    pub socket: Option<PathBuf>,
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
    // Schema: address is "t7" forever; name is optional.
    let address = get(&["address", "id", "name", "terminal"]).unwrap_or_default();
    let label = match (get(&["name", "title"]), address.is_empty()) {
        (Some(name), false) if name != address => format!("{address} {name}"),
        _ if !address.is_empty() => address.clone(),
        _ => "terminal".into(),
    };
    // Schema: status is an object {state: idle|working|blocked|...}.
    let detail = v
        .get("status")
        .and_then(|s| s.get("state"))
        .and_then(Value::as_str)
        .map(str::to_string)
        .or_else(|| get(&["status", "state", "program", "cwd", "machine"]))
        .unwrap_or_else(|| {
            if label == "terminal" {
                let s = v.to_string();
                if s.len() > 60 { format!("{}…", &s[..60]) } else { s }
            } else {
                String::new()
            }
        });
    Entry { label, detail, address, output: Vec::new() }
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

/// One plain-mode JSON-RPC call on a fresh connection.
/// `timeout_ms` is the read timeout; terminal.send can legitimately
/// take seconds (draft/quiet wait), so callers give it longer and
/// run it off the UI thread.
#[cfg(unix)]
pub fn rpc_call(
    path: &PathBuf,
    method: &str,
    params: Value,
    timeout_ms: u64,
) -> Result<Value, String> {
    use std::os::unix::net::UnixStream;
    let mut stream = UnixStream::connect(path).map_err(|e| e.to_string())?;
    stream
        .set_read_timeout(Some(Duration::from_millis(timeout_ms)))
        .ok();
    let req = json!({"jsonrpc":"2.0","id":1,"method":method,"params":params});
    writeln!(stream, "{req}").map_err(|e| e.to_string())?;
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).map_err(|e| e.to_string())?;
    if line.trim().is_empty() {
        return Err(format!("{method}: empty reply"));
    }
    let v: Value = serde_json::from_str(&line).map_err(|e| e.to_string())?;
    if let Some(err) = v.get("error") {
        // Error shape: {code, message, data:{kind, hint}}.
        let msg = err
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("error");
        let kind = err
            .get("data")
            .and_then(|d| d.get("kind"))
            .and_then(Value::as_str)
            .unwrap_or("");
        return Err(if kind.is_empty() {
            format!("{method}: {msg}")
        } else {
            format!("{method}: {msg} ({kind})")
        });
    }
    Ok(v.get("result").cloned().unwrap_or(Value::Null))
}

/// Decode a `terminal.read` result (`{text, complete, how}` in the
/// schema) into lines, defensively.
pub fn decode_read_result(result: &Value) -> Result<Vec<String>, String> {
    if let Some(text) = result.get("text").and_then(Value::as_str) {
        return Ok(text.lines().map(str::to_string).collect());
    }
    if let Some(lines) = result.get("lines").and_then(Value::as_array) {
        return Ok(lines
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect());
    }
    if let Some(text) = result.as_str() {
        return Ok(text.lines().map(str::to_string).collect());
    }
    Err(format!("terminal.read: unexpected result shape: {result}"))
}

/// Fetch recent output for one terminal. Live only; demo output is
/// maintained by the host. Errors are strings for the pane/status
/// bar, never panics.
pub fn read_terminal(snap: &Snapshot, address: &str) -> Result<Vec<String>, String> {
    #[cfg(unix)]
    {
        let path = snap
            .socket
            .as_ref()
            .ok_or("terminal.read: no hc socket (demo)")?;
        let result = rpc_call(
            path,
            "terminal.read",
            json!({"terminal": address, "lines": 100}),
            800,
        )?;
        return decode_read_result(&result);
    }
    #[cfg(not(unix))]
    {
        let _ = (snap, address);
        Err("terminal.read: unix socket only".into())
    }
}

/// Submit one line with `terminal.send` (paste + Enter; may wait
/// for a draft / quiet period, hence the long timeout — run this
/// off the UI thread).
pub fn send_line(socket: &PathBuf, address: &str, text: &str) -> Result<(), String> {
    #[cfg(unix)]
    {
        rpc_call(
            socket,
            "terminal.send",
            json!({"terminal": address, "text": text}),
            65_000,
        )?;
        Ok(())
    }
    #[cfg(not(unix))]
    {
        let _ = (socket, address, text);
        Err("terminal.send: unix socket only".into())
    }
}

pub fn demo_snapshot(reason: &str) -> Snapshot {
    Snapshot {
        source: format!("demo data ({reason})"),
        live: false,
        terminals: vec![
            Entry {
                label: "t1 claude".into(),
                detail: "working (demo)".into(),
                address: "t1".into(),
                output: vec![
                    "(demo output — no live hc)".into(),
                    "$ echo hello from t1".into(),
                    "hello from t1".into(),
                    "working… (simulated)".into(),
                ],
            },
            Entry {
                label: "t2 codex".into(),
                detail: "blocked (demo)".into(),
                address: "t2".into(),
                output: vec![
                    "(demo output — no live hc)".into(),
                    "waiting for approval… (simulated)".into(),
                ],
            },
            Entry {
                label: "t3 shell".into(),
                detail: "idle (demo)".into(),
                address: "t3".into(),
                output: vec![
                    "(demo output — no live hc)".into(),
                    "$ ".into(),
                ],
            },
        ],
        machines: vec![Entry {
            label: "this machine".into(),
            detail: "demo".into(),
            address: String::new(),
            output: Vec::new(),
        }],
        socket: None,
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
                        socket: Some(path.clone()),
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
        assert_eq!(e.address, "t7");
        // Schema shape: address + name + status object.
        let e = entry_from(&json!({
            "address":"t7","name":"reviewer",
            "status":{"state":"blocked"},"state":"live"
        }));
        assert_eq!(e.address, "t7");
        assert_eq!(e.label, "t7 reviewer");
        assert_eq!(e.detail, "blocked");
        let e2 = entry_from(&json!({"weird":true}));
        assert_eq!(e2.label, "terminal");
    }

    #[test]
    fn read_result_decoding() {
        let lines = decode_read_result(
            &json!({"text":"one\ntwo\n","complete":true,"how":"screen"}),
        )
        .unwrap();
        assert_eq!(lines, vec!["one", "two"]);
        assert!(decode_read_result(&json!({"nope":1})).is_err());
    }

    /// Mock hc socket: answers terminal.read / terminal.send and
    /// records the requests, so param names are pinned to the
    /// schema without a live core.
    #[cfg(unix)]
    #[test]
    fn mock_socket_read_and_send() {
        use std::io::{BufRead, BufReader, Write};
        use std::os::unix::net::UnixListener;
        let dir = std::env::temp_dir()
            .join(format!("rtui-hc-mock-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("hc.sock");
        let _ = std::fs::remove_file(&path);
        let listener = UnixListener::bind(&path).unwrap();
        let server = std::thread::spawn(move || {
            let mut requests = Vec::new();
            for _ in 0..2 {
                let (stream, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                let req: Value = serde_json::from_str(&line).unwrap();
                let result = match req["method"].as_str() {
                    Some("terminal.read") => {
                        json!({"text":"$ ls\nfile.txt\n","complete":true,"how":"screen"})
                    }
                    Some("terminal.send") => json!({"turn":1}),
                    other => panic!("unexpected method {other:?}"),
                };
                requests.push(req);
                let mut w = stream;
                writeln!(w, "{}", json!({"jsonrpc":"2.0","id":1,"result":result}))
                    .unwrap();
            }
            requests
        });
        let snap = Snapshot {
            source: "hc connected (mock)".into(),
            live: true,
            terminals: Vec::new(),
            machines: Vec::new(),
            socket: Some(path.clone()),
        };
        let lines = read_terminal(&snap, "t7").unwrap();
        assert_eq!(lines, vec!["$ ls", "file.txt"]);
        send_line(&path, "t7", "echo hi").unwrap();
        let requests = server.join().unwrap();
        assert_eq!(requests[0]["params"]["terminal"], "t7");
        assert_eq!(requests[0]["params"]["lines"], 100);
        assert_eq!(requests[1]["params"]["terminal"], "t7");
        assert_eq!(requests[1]["params"]["text"], "echo hi");
        std::fs::remove_dir_all(&dir).ok();
    }
}
