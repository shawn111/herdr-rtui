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
//! - Live updates (verified 2026-12-11, schema + schema/README.md
//!   "Events"): `events.subscribe {}` (all filters optional:
//!   `terminal`, `children_of`, `labels`, `docs`) replies
//!   `{seq, terminals, channel}`; in plain mode `channel` is null
//!   and "this connection now carries only notifications" — no
//!   framed connection needed. Notifications are JSON-RPC without
//!   an id: `event {seq, type, terminal, data}` (types created,
//!   lost, restarted, keep, finished, removed, status, turn,
//!   title, labels, size, foreground, doc), `heartbeat {seq}`
//!   every 15 s, and `missed {seq, terminals}` + fresh snapshot
//!   for a subscriber that fell behind. So a dedicated plain
//!   connection per subscription is the documented shape.
//!   `agents()`/`spaces()`/`terminals()` are herdr-app *mod* APIs
//!   (`api/herdr.d.ts`), not hc RPC methods.
//! - Socket: `$HC_SOCKET` overrides; else `$XDG_RUNTIME_DIR/herdr-core/
//!   <session>.sock`, else `$TMPDIR/herdr-core/…` (Termux: also
//!   `$PREFIX/tmp/herdr-core/…`, no `/run/user` there), else
//!   `/run/user/<uid>/herdr-core/…`, else the session state dir
//!   `~/.local/state/herdr-core/<session>/`.
//!   Session from `$HC_SESSION`, default `default` (docs/security.md).
//!
//! `terminals[]` entries are `Terminal` records in the schema
//! (`address` "t7", `name`, `status {state, ...}`, `state`, cols/
//! rows, …), but none of this has run against a live hc here, so
//! decoding stays defensive. Nothing here invents an RPC method.

use serde_json::Value;
#[cfg(any(unix, test))]
use serde_json::json;
#[cfg(unix)]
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
    /// Working directory from the terminal record (`cwd` /
    /// `working_directory` / `workdir`), when present. Not in
    /// the verified schema notes, so decoding is defensive and
    /// absence is normal — file/git bindings then fall back to
    /// the process cwd and label it as such.
    pub cwd: Option<String>,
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
    /// Socket paths tried and what happened, for `--check`.
    pub diagnostic: Vec<String>,
    /// True when demo is because no hc answered (not `--demo`).
    pub hc_missing: bool,
}

#[allow(dead_code)]
pub fn socket_candidates() -> Vec<PathBuf> {
    socket_candidates_with(None, None)
}

/// Candidates with config/CLI overrides: explicit socket first,
/// then $HC_SOCKET, then session-derived paths (session from
/// override, else $HC_SESSION, else "default").
pub fn socket_candidates_with(
    socket_override: Option<&std::path::Path>,
    session_override: Option<&str>,
) -> Vec<PathBuf> {
    // /run/user/<uid> without a libc dep: read it from /proc/self.
    #[cfg(unix)]
    let uid = std::fs::read_to_string("/proc/self/status").ok().and_then(|status| {
        status
            .lines()
            .find(|l| l.starts_with("Uid:"))
            .and_then(|l| l.split_whitespace().nth(1).map(str::to_string))
    });
    #[cfg(not(unix))]
    let uid: Option<String> = None;
    socket_candidates_from(
        socket_override,
        session_override,
        &|v| std::env::var(v).ok(),
        uid.as_deref(),
    )
}

/// Pure candidate list (env injected for tests). Derived paths
/// are Unix-only; on Windows hc has no verified transport yet
/// (named pipe / TCP unverified), so only explicit overrides are
/// listed and snapshot() reports demo-only honestly instead of
/// probing nonsense paths. Termux (Android) is Unix: XDG_RUNTIME_DIR
/// is normally unset and /run/user does not exist, so $TMPDIR and
/// $PREFIX/tmp (the Termux tmp dir) are searched, and HOME falls
/// back to the sibling of a Termux $PREFIX.
fn socket_candidates_from(
    socket_override: Option<&std::path::Path>,
    session_override: Option<&str>,
    get: &dyn Fn(&str) -> Option<String>,
    uid: Option<&str>,
) -> Vec<PathBuf> {
    let session = session_override
        .map(str::to_string)
        .unwrap_or_else(|| get("HC_SESSION").filter(|v| !v.is_empty()).unwrap_or_else(|| "default".into()));
    let mut out: Vec<PathBuf> = Vec::new();
    let mut push = |p: PathBuf| {
        if !out.contains(&p) {
            out.push(p);
        }
    };
    if let Some(p) = socket_override {
        push(p.to_path_buf());
    }
    if let Some(p) = get("HC_SOCKET").filter(|v| !v.is_empty()) {
        push(PathBuf::from(p));
    }
    #[cfg(unix)]
    {
        let sock = format!("{session}.sock");
        if let Some(x) = get("XDG_RUNTIME_DIR").filter(|v| !v.is_empty()) {
            push(PathBuf::from(x).join("herdr-core").join(&sock));
        }
        if let Some(x) = get("TMPDIR").filter(|v| !v.is_empty()) {
            push(PathBuf::from(x).join("herdr-core").join(&sock));
        }
        let prefix = get("PREFIX").filter(|v| !v.is_empty()).map(PathBuf::from);
        let termux = prefix.as_deref().is_some_and(|p| {
            p.components().any(|c| c.as_os_str() == "com.termux") || p.ends_with("files/usr")
        });
        if let Some(prefix) = &prefix {
            if termux {
                push(prefix.join("tmp/herdr-core").join(&sock));
            }
        }
        if !termux {
            if let Some(uid) = uid {
                push(PathBuf::from(format!("/run/user/{uid}")).join("herdr-core").join(&sock));
            }
        }
        let home = get("HOME").filter(|v| !v.is_empty()).map(PathBuf::from).or_else(|| {
            prefix
                .as_deref()
                .filter(|_| termux)
                .and_then(|p| p.parent().map(|parent| parent.join("home")))
        });
        if let Some(home) = home {
            push(
                home.join(".local/state/herdr-core")
                    .join(&session)
                    .join(&sock),
            );
        }
    }
    #[cfg(not(unix))]
    let _ = (session, uid);
    out
}

#[allow(dead_code)]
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
    let cwd = get(&["cwd", "working_directory", "workdir"]);
    Entry { label, detail, address, output: Vec::new(), cwd }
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
#[allow(dead_code)]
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
        Err("terminal.read: hc Unix-socket transport not available on this platform".into())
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
        Err("terminal.send: hc Unix-socket transport not available on this platform".into())
    }
}

/// Messages from the live-updates thread to the TUI loop.
#[derive(Debug, Clone, PartialEq)]
#[allow(dead_code)]
pub enum LiveEvent {
    /// `events.subscribe` reply received; notifications follow.
    Subscribed,
    /// A relevant fact changed (event type, or "missed").
    /// The host re-snapshots rather than applying deltas, so a
    /// missed snapshot and a normal event take the same path.
    Changed(String),
    /// Connection lost / subscribe failed; thread retries with
    /// backoff. Carries a short reason for the status bar.
    Disconnected(String),
}

/// Event types that change what the sidebar/mod shows. `size`,
/// `foreground` (~2/s) and `doc` are not displayed, so they do
/// not trigger a refresh — that keeps a busy core from making
/// the host re-snapshot constantly.
#[allow(dead_code)]
pub fn event_is_relevant(kind: &str) -> bool {
    matches!(
        kind,
        "created" | "lost" | "restarted" | "keep" | "finished"
            | "removed" | "status" | "turn" | "title" | "labels"
    )
}

/// Classify one plain-mode notification line. Returns None for
/// heartbeats, irrelevant events, and anything unparseable
/// (a stray line must never kill the feed).
#[allow(dead_code)]
pub fn classify_notification(line: &str) -> Option<LiveEvent> {
    let v: Value = serde_json::from_str(line).ok()?;
    match v.get("method").and_then(Value::as_str) {
        Some("event") => {
            let kind = v
                .get("params")
                .and_then(|p| p.get("type"))
                .and_then(Value::as_str)
                .unwrap_or("");
            if event_is_relevant(kind) {
                Some(LiveEvent::Changed(kind.to_string()))
            } else {
                None
            }
        }
        // Fell behind: fresh snapshot follows in params; the
        // host re-snapshots anyway, same as any change.
        Some("missed") => Some(LiveEvent::Changed("missed".into())),
        _ => None, // heartbeat and anything else: liveness only
    }
}

/// Reconnect backoff: double each failure, capped.
#[allow(dead_code)]
pub fn next_backoff(current: Duration) -> Duration {
    (current * 2).min(Duration::from_secs(10))
}

#[allow(dead_code)]
const EVENT_BACKOFF_START: Duration = Duration::from_millis(500);
/// Heartbeats arrive every 15 s; silence well past that means a
/// dead connection, so reconnect instead of waiting forever.
#[allow(dead_code)]
const EVENT_SILENCE_LIMIT: Duration = Duration::from_secs(45);
#[allow(dead_code)]
const EVENT_LINE_LIMIT: usize = 4 * 1024 * 1024;

/// Spawn the live-updates thread: a dedicated plain-mode
/// connection holding `events.subscribe {}` (documented shape —
/// after the reply the connection carries only notifications).
/// Reconnects with backoff until `stop` is set or the receiver
/// goes away. Errors are reported, never panics.
#[cfg(unix)]
pub fn spawn_events(
    socket: PathBuf,
    tx: std::sync::mpsc::Sender<LiveEvent>,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
) -> std::thread::JoinHandle<()> {
    spawn_events_with_backoff(socket, tx, stop, EVENT_BACKOFF_START)
}

#[cfg(unix)]
fn spawn_events_with_backoff(
    socket: PathBuf,
    tx: std::sync::mpsc::Sender<LiveEvent>,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    backoff_start: Duration,
) -> std::thread::JoinHandle<()> {
    use std::os::unix::net::UnixStream;
    use std::sync::atomic::Ordering;
    std::thread::spawn(move || {
        let mut backoff = backoff_start;
        while !stop.load(Ordering::Relaxed) {
            let outcome = (|| -> Result<(), String> {
                let mut stream =
                    UnixStream::connect(&socket).map_err(|e| e.to_string())?;
                // Short read timeout so stop/silence are checked
                // regularly instead of blocking on read forever.
                stream
                    .set_read_timeout(Some(Duration::from_millis(500)))
                    .ok();
                let req = json!({"jsonrpc":"2.0","id":1,
                    "method":"events.subscribe","params":{}});
                writeln!(stream, "{req}").map_err(|e| e.to_string())?;
                let mut reader = LineReader::new(
                    stream.try_clone().map_err(|e| e.to_string())?,
                );
                // First line: the subscribe reply {seq, terminals}.
                let reply = read_line_bounded(&mut reader, &stop)?;
                let v: Value =
                    serde_json::from_str(&reply).map_err(|e| e.to_string())?;
                if let Some(err) = v.get("error") {
                    return Err(format!("events.subscribe: {err}"));
                }
                if v.get("result").and_then(|r| r.get("seq")).is_none() {
                    return Err("events.subscribe: reply has no seq".into());
                }
                if tx.send(LiveEvent::Subscribed).is_err() {
                    return Ok(()); // host gone
                }
                backoff = backoff_start;
                let mut last_heard = std::time::Instant::now();
                loop {
                    if stop.load(Ordering::Relaxed) {
                        return Ok(());
                    }
                    match reader.read_line() {
                        Ok(Some(line)) => {
                            last_heard = std::time::Instant::now();
                            if let Some(ev) = classify_notification(&line) {
                                if tx.send(ev).is_err() {
                                    return Ok(());
                                }
                            }
                        }
                        Ok(None) => {
                            if last_heard.elapsed() > EVENT_SILENCE_LIMIT {
                                return Err("no heartbeat for 45s".into());
                            }
                        }
                        Err(e) => return Err(e),
                    }
                }
            })();
            if stop.load(Ordering::Relaxed) {
                break;
            }
            match outcome {
                Ok(()) => break, // receiver gone / stopped cleanly
                Err(e) => {
                    if tx.send(LiveEvent::Disconnected(e)).is_err() {
                        break;
                    }
                }
            }
            // Interruptible backoff sleep.
            let deadline = std::time::Instant::now() + backoff;
            while std::time::Instant::now() < deadline
                && !stop.load(Ordering::Relaxed)
            {
                std::thread::sleep(Duration::from_millis(20));
            }
            backoff = next_backoff(backoff);
        }
    })
}

/// Read one line, retrying through read timeouts until stop.
/// Used for the subscribe reply (a wedged core must not hang quit).
#[cfg(unix)]
fn read_line_bounded(
    reader: &mut LineReader,
    stop: &std::sync::atomic::AtomicBool,
) -> Result<String, String> {
    use std::sync::atomic::Ordering;
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    loop {
        if stop.load(Ordering::Relaxed) {
            return Err("stopped".into());
        }
        match reader.read_line()? {
            Some(line) => return Ok(line),
            None if std::time::Instant::now() > deadline => {
                return Err("events.subscribe: reply timed out".into());
            }
            None => {}
        }
    }
}

/// Line reader that keeps partial lines across read timeouts, so
/// a notification split over TCP-like chunk boundaries (or a
/// timeout mid-line) is never truncated.
#[cfg(unix)]
struct LineReader {
    inner: BufReader<std::os::unix::net::UnixStream>,
    partial: Vec<u8>,
}

#[cfg(unix)]
impl LineReader {
    fn new(stream: std::os::unix::net::UnixStream) -> Self {
        LineReader { inner: BufReader::new(stream), partial: Vec::new() }
    }
    /// Ok(Some(line)) full line, Ok(None) read timeout,
    /// Err on EOF / IO error / over-long line.
    fn read_line(&mut self) -> Result<Option<String>, String> {
        use std::io::BufRead as _;
        loop {
            if let Some(pos) = self.partial.iter().position(|b| *b == b'\n') {
                let line: Vec<u8> = self.partial.drain(..=pos).collect();
                return Ok(Some(String::from_utf8_lossy(&line).into_owned()));
            }
            if self.partial.len() > EVENT_LINE_LIMIT {
                return Err("notification line too long".into());
            }
            match self.inner.fill_buf() {
                Ok([]) => return Err("connection closed".into()),
                Ok(buf) => {
                    let buf = buf.to_vec();
                    let n = buf.len();
                    self.partial.extend_from_slice(&buf);
                    self.inner.consume(n);
                }
                Err(e)
                    if e.kind() == std::io::ErrorKind::WouldBlock
                        || e.kind() == std::io::ErrorKind::TimedOut =>
                {
                    return Ok(None);
                }
                Err(e) => return Err(e.to_string()),
            }
        }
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
                cwd: None,
            },
            Entry {
                label: "t2 codex".into(),
                detail: "blocked (demo)".into(),
                address: "t2".into(),
                output: vec![
                    "(demo output — no live hc)".into(),
                    "waiting for approval… (simulated)".into(),
                ],
                cwd: None,
            },
            Entry {
                label: "t3 shell".into(),
                detail: "idle (demo)".into(),
                address: "t3".into(),
                output: vec![
                    "(demo output — no live hc)".into(),
                    "$ ".into(),
                ],
                cwd: None,
            },
        ],
        machines: vec![Entry {
            label: "this machine".into(),
            detail: "demo".into(),
            address: String::new(),
            output: Vec::new(),
            cwd: None,
        }],
        socket: None,
        diagnostic: vec![reason.to_string()],
        hc_missing: false,
    }
}

/// Demo snapshot for "hc did not answer": the reason and the
/// remedy ride in `source` so tab/status bars cannot show a
/// bare, unexplained "demo".
fn missing_hc_snapshot(diagnostic: Vec<String>, any_socket_existed: bool) -> Snapshot {
    let reason = if any_socket_existed {
        "hc socket found but not answering — start/restart hc or set HC_SOCKET"
    } else {
        "hc not found — start hc or set HC_SOCKET"
    };
    let mut snap = demo_snapshot(reason);
    snap.diagnostic = diagnostic;
    snap.hc_missing = true;
    snap
}

/// Live hc if a socket answers, otherwise clearly-labelled demo data.
/// Never starts a server, never runs `hc` as a subprocess.
#[allow(dead_code)]
pub fn snapshot(force_demo: bool) -> Snapshot {
    snapshot_with(force_demo, None, None)
}

pub fn snapshot_with(
    force_demo: bool,
    socket_override: Option<&std::path::Path>,
    session_override: Option<&str>,
) -> Snapshot {
    if force_demo {
        let mut snap = demo_snapshot("--demo: hc socket not probed");
        snap.diagnostic = vec!["--demo: hc socket not probed".into()];
        return snap;
    }
    #[cfg(unix)]
    {
        // Try every candidate: a stale socket file at an early
        // path must not hide a live core at a later one.
        let mut diagnostic = Vec::new();
        let mut any_existed = false;
        for path in socket_candidates_with(socket_override, session_override) {
            if !path.exists() {
                diagnostic.push(format!("{} — not found", path.display()));
                continue;
            }
            any_existed = true;
            match rpc_over_socket(&path) {
                Ok((terminals, machines)) => {
                    diagnostic.push(format!("{} — connected", path.display()));
                    return Snapshot {
                        source: format!("hc connected ({})", path.display()),
                        live: true,
                        terminals,
                        machines,
                        socket: Some(path.clone()),
                        diagnostic,
                        hc_missing: false,
                    };
                }
                Err(e) => diagnostic
                    .push(format!("{} — exists but failed: {e}", path.display())),
            }
        }
        if diagnostic.is_empty() {
            diagnostic.push("no socket candidates (no HOME/XDG_RUNTIME_DIR/TMPDIR)".into());
        }
        missing_hc_snapshot(diagnostic, any_existed)
    }
    #[cfg(not(unix))]
    {
        let _ = (socket_override, session_override);
        let mut snap = demo_snapshot(
            "hc transport is a Unix socket; no Windows transport \
             verified yet, demo only on this platform",
        );
        snap.diagnostic =
            vec!["Windows: no verified hc transport yet".into()];
        snap.hc_missing = true;
        snap
    }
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
    fn missing_hc_demo_says_what_to_do() {
        let s = missing_hc_snapshot(vec!["/run/x.sock — not found".into()], false);
        assert!(!s.live && s.hc_missing);
        assert!(s.source.contains("hc not found"), "{}", s.source);
        assert!(s.source.contains("start hc"), "{}", s.source);
        assert!(s.source.contains("HC_SOCKET"), "{}", s.source);
        assert_eq!(s.diagnostic.len(), 1);
        let s = missing_hc_snapshot(vec!["/run/x.sock — exists but failed: refused".into()], true);
        assert!(s.source.contains("not answering"), "{}", s.source);
        // Forced demo is not "hc missing".
        assert!(!demo_snapshot("--demo").hc_missing);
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
        assert_eq!(e.cwd, None);
        let e = entry_from(&json!({
            "address":"t8","cwd":"/tmp/project",
            "status":{"state":"working"}
        }));
        assert_eq!(e.cwd.as_deref(), Some("/tmp/project"));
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
            diagnostic: Vec::new(),
            hc_missing: false,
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
    #[test]
    fn notification_classification() {
        let ev = |s: &str| classify_notification(s);
        assert_eq!(
            ev(r#"{"jsonrpc":"2.0","method":"event","params":{"seq":42,"type":"status","terminal":"t7","data":{}}}"#),
            Some(LiveEvent::Changed("status".into()))
        );
        assert_eq!(
            ev(r#"{"jsonrpc":"2.0","method":"event","params":{"seq":43,"type":"created","terminal":"t8","data":{}}}"#),
            Some(LiveEvent::Changed("created".into()))
        );
        // Heartbeat: liveness only.
        assert_eq!(
            ev(r#"{"jsonrpc":"2.0","method":"heartbeat","params":{"seq":42}}"#),
            None
        );
        // Not displayed: no refresh churn.
        for kind in ["foreground", "size", "doc"] {
            let line = format!(
                r#"{{"jsonrpc":"2.0","method":"event","params":{{"seq":1,"type":"{kind}","terminal":"t7","data":{{}}}}}}"#
            );
            assert_eq!(ev(&line), None, "{kind}");
        }
        // Fell behind: refresh like any change.
        assert_eq!(
            ev(r#"{"jsonrpc":"2.0","method":"missed","params":{"seq":57,"terminals":[]}}"#),
            Some(LiveEvent::Changed("missed".into()))
        );
        assert_eq!(ev("not json"), None);
        assert_eq!(ev(r#"{"jsonrpc":"2.0","id":1,"result":{}}"#), None);
    }

    #[test]
    fn backoff_doubles_and_caps() {
        let mut b = Duration::from_millis(500);
        b = next_backoff(b);
        assert_eq!(b, Duration::from_secs(1));
        for _ in 0..10 {
            b = next_backoff(b);
        }
        assert_eq!(b, Duration::from_secs(10));
    }

    /// Mock hc: subscribe reply, then notifications, then drop
    /// the connection; client must report Subscribed, relevant
    /// changes only, Disconnected, then reconnect and resubscribe.
    #[cfg(unix)]
    #[test]
    fn mock_socket_events_subscribe_and_reconnect() {
        use std::io::{BufRead, BufReader, Write};
        use std::os::unix::net::UnixListener;
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::Arc;
        let dir = std::env::temp_dir()
            .join(format!("rtui-hc-events-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("hc.sock");
        let _ = std::fs::remove_file(&path);
        let listener = UnixListener::bind(&path).unwrap();
        let server = std::thread::spawn(move || {
            let mut requests = Vec::new();
            // Connection 1: subscribe, notify, drop.
            let (stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            requests.push(serde_json::from_str::<Value>(&line).unwrap());
            let mut w = stream;
            writeln!(w, "{}", json!({"jsonrpc":"2.0","id":1,"result":
                {"seq":41,"terminals":[],"channel":null}})).unwrap();
            writeln!(w, "{}", json!({"jsonrpc":"2.0","method":"heartbeat",
                "params":{"seq":41}})).unwrap();
            writeln!(w, "{}", json!({"jsonrpc":"2.0","method":"event",
                "params":{"seq":42,"type":"status","terminal":"t7",
                "data":{"status":{"state":"blocked"}}}})).unwrap();
            writeln!(w, "{}", json!({"jsonrpc":"2.0","method":"event",
                "params":{"seq":43,"type":"foreground","terminal":"t7",
                "data":null}})).unwrap();
            writeln!(w, "{}", json!({"jsonrpc":"2.0","method":"missed",
                "params":{"seq":57,"terminals":[]}})).unwrap();
            drop(w);
            drop(reader);
            // Connection 2: the reconnect; subscribe again, hold
            // open until the client goes away (stop flag).
            let (stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            requests.push(serde_json::from_str::<Value>(&line).unwrap());
            let mut w = stream;
            writeln!(w, "{}", json!({"jsonrpc":"2.0","id":1,"result":
                {"seq":57,"terminals":[],"channel":null}})).unwrap();
            // Block until client disconnects.
            let mut sink = String::new();
            let _ = reader.read_line(&mut sink);
            requests
        });
        let (tx, rx) = std::sync::mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let handle = spawn_events_with_backoff(
            path.clone(),
            tx,
            stop.clone(),
            Duration::from_millis(10),
        );
        let recv = |rx: &std::sync::mpsc::Receiver<LiveEvent>| {
            rx.recv_timeout(Duration::from_secs(5))
                .expect("event within 5s")
        };
        assert_eq!(recv(&rx), LiveEvent::Subscribed);
        assert_eq!(recv(&rx), LiveEvent::Changed("status".into()));
        // foreground filtered out; missed is next.
        assert_eq!(recv(&rx), LiveEvent::Changed("missed".into()));
        assert!(matches!(recv(&rx), LiveEvent::Disconnected(_)));
        // Reconnected + resubscribed automatically.
        assert_eq!(recv(&rx), LiveEvent::Subscribed);
        stop.store(true, Ordering::Relaxed);
        drop(rx);
        handle.join().unwrap();
        let requests = server.join().unwrap();
        assert_eq!(requests.len(), 2);
        for req in &requests {
            assert_eq!(req["method"], "events.subscribe");
            assert_eq!(req["params"], json!({}));
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[cfg(unix)]
    #[test]
    fn termux_socket_candidates() {
        let env = |pairs: &[(&str, &str)]| {
            let pairs: Vec<(String, String)> =
                pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
            move |var: &str| pairs.iter().find(|(k, _)| k == var).map(|(_, v)| v.clone())
        };
        // Normal Termux env: TMPDIR == $PREFIX/tmp (deduped), no
        // /run/user candidate, HOME state dir last.
        let get = env(&[
            ("HOME", "/data/data/com.termux/files/home"),
            ("PREFIX", "/data/data/com.termux/files/usr"),
            ("TMPDIR", "/data/data/com.termux/files/usr/tmp"),
        ]);
        assert_eq!(
            socket_candidates_from(None, None, &get, Some("10123")),
            vec![
                PathBuf::from("/data/data/com.termux/files/usr/tmp/herdr-core/default.sock"),
                PathBuf::from(
                    "/data/data/com.termux/files/home/.local/state/herdr-core/default/default.sock"
                ),
            ]
        );
        // HOME/TMPDIR stripped: PREFIX alone still yields both.
        let get = env(&[("PREFIX", "/data/data/com.termux/files/usr")]);
        assert_eq!(
            socket_candidates_from(None, Some("work"), &get, Some("10123")),
            vec![
                PathBuf::from("/data/data/com.termux/files/usr/tmp/herdr-core/work.sock"),
                PathBuf::from(
                    "/data/data/com.termux/files/home/.local/state/herdr-core/work/work.sock"
                ),
            ]
        );
        // Desktop Linux unchanged: XDG, TMPDIR, /run/user, state.
        let get = env(&[("HOME", "/home/u"), ("XDG_RUNTIME_DIR", "/run/user/1000")]);
        assert_eq!(
            socket_candidates_from(None, None, &get, Some("1000")),
            vec![
                PathBuf::from("/run/user/1000/herdr-core/default.sock"),
                PathBuf::from("/home/u/.local/state/herdr-core/default/default.sock"),
            ]
        );
    }
}
