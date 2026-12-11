//! Read-only workspace access for mods: the selected terminal's
//! working directory (or the process cwd — see [`crate::HerdrData`]),
//! file listing/reading, and git status/diff.
//!
//! Safety model: mods get no exec and no writes. The host runs
//! only fixed read-only `git status` / `git diff` commands (with a
//! timeout and output cap) and reads files under the workdir or
//! the config homes; canonicalised paths must stay under one of
//! those roots, so `../` and symlink escapes are rejected. Reads
//! are capped at 64 KiB, listings at 500 entries, diffs at
//! 64 KiB / 2000 lines.
//!
//! Demo data (`live == false`) never touches the disk: bindings
//! return a small labelled fixture (`demo-workspace/…`) so
//! `--demo` / `--snapshot` output is deterministic and contains
//! no real paths.

use serde::Serialize;
use serde_json::{json, Value};
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub const READ_CAP: usize = 64 * 1024;
pub const LIST_CAP: usize = 500;
pub const DIFF_LINE_CAP: usize = 2000;
const GIT_TIMEOUT: Duration = Duration::from_secs(2);
const GIT_OUTPUT_CAP: usize = 256 * 1024;

/// Where file/git bindings operate, derived from [`crate::HerdrData`]
/// on every load / `set_data`, so clicking another terminal in
/// the sidebar re-points the bindings at that terminal's cwd.
#[derive(Debug, Clone)]
pub struct WorkspaceContext {
    /// Directory files/diff are relative to.
    pub workdir: PathBuf,
    /// Honest label: "selected terminal cwd",
    /// "process cwd (terminal record has no cwd)", "demo fixture".
    pub source: String,
    /// Demo data: return the fixture, never touch the disk.
    pub demo: bool,
    /// Extra read roots (config homes) besides the workdir.
    pub extra_roots: Vec<PathBuf>,
    /// Selected terminal address, for display.
    pub terminal: Option<String>,
}

impl Default for WorkspaceContext {
    fn default() -> Self {
        WorkspaceContext {
            workdir: std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
            source: "process cwd".into(),
            demo: false,
            extra_roots: Vec::new(),
            terminal: None,
        }
    }
}

impl WorkspaceContext {
    pub fn from_data(data: &crate::HerdrData) -> Self {
        if !data.live {
            return WorkspaceContext {
                workdir: PathBuf::from("demo-workspace"),
                source: "demo fixture".into(),
                demo: true,
                extra_roots: Vec::new(),
                terminal: data.selected.clone(),
            };
        }
        let (workdir, source) = match &data.workdir {
            Some(w) if !w.is_empty() => (
                PathBuf::from(w),
                if data.workdir_source.is_empty() {
                    "selected terminal cwd".to_string()
                } else {
                    data.workdir_source.clone()
                },
            ),
            _ => (
                std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
                "process cwd (terminal record has no cwd)".to_string(),
            ),
        };
        WorkspaceContext {
            workdir,
            source,
            demo: false,
            extra_roots: data.config_roots.iter().map(PathBuf::from).collect(),
            terminal: data.selected.clone(),
        }
    }

    fn roots(&self) -> Vec<PathBuf> {
        let mut roots = vec![self.workdir.clone()];
        roots.extend(self.extra_roots.iter().cloned());
        roots
            .iter()
            .filter_map(|r| std::fs::canonicalize(r).ok())
            .collect()
    }

    /// Resolve `path` (relative to the workdir, or absolute) and
    /// require the canonical result to stay under a read root.
    fn resolve_guarded(&self, path: &str) -> Result<PathBuf, String> {
        if path.is_empty() {
            return Err("path is empty".into());
        }
        let raw = Path::new(path);
        let candidate = if raw.is_absolute() {
            raw.to_path_buf()
        } else {
            self.workdir.join(raw)
        };
        let canon = std::fs::canonicalize(&candidate)
            .map_err(|e| format!("{path}: {e}"))?;
        if self.roots().iter().any(|r| canon.starts_with(r)) {
            Ok(canon)
        } else {
            Err(format!(
                "{path}: outside the workdir/config roots (read access is bounded)"
            ))
        }
    }

    /// Path as shown to mods: relative to the workdir when inside
    /// it, else absolute (config-home files).
    fn display_path(&self, canon: &Path) -> String {
        if let Ok(root) = std::fs::canonicalize(&self.workdir) {
            if let Ok(rel) = canon.strip_prefix(&root) {
                if rel.as_os_str().is_empty() {
                    return ".".into();
                }
                return rel
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy().into_owned())
                    .collect::<Vec<_>>()
                    .join("/");
            }
        }
        canon.to_string_lossy().into_owned()
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct FileEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
}

/// Dispatch one host call from JS. Always returns a JSON envelope
/// string: `{"ok":true,"result":…}` or `{"ok":false,"error":…}`;
/// the JS wrapper parses it and throws on error.
pub fn host_call(ctx: &WorkspaceContext, op: &str, arg: Option<&str>) -> String {
    let result = match op {
        "workdir" => Ok(workdir_json(ctx)),
        "files" => list_files(ctx, arg).map(|v| serde_json::to_value(v).unwrap_or(Value::Null)),
        "readFile" => arg
            .ok_or_else(|| "readFile(path): path required".to_string())
            .and_then(|p| read_file(ctx, p)),
        "gitStatus" => Ok(git_status(ctx)),
        "gitDiff" => git_diff(ctx, arg),
        other => Err(format!("unknown host call {other}")),
    };
    match result {
        Ok(v) => json!({"ok": true, "result": v}).to_string(),
        Err(e) => json!({"ok": false, "error": e}).to_string(),
    }
}

pub fn workdir_json(ctx: &WorkspaceContext) -> Value {
    json!({
        "path": if ctx.demo { "demo-workspace".to_string() }
                else { ctx.workdir.to_string_lossy().into_owned() },
        "source": ctx.source,
        "demo": ctx.demo,
        "terminal": ctx.terminal,
    })
}

pub fn list_files(ctx: &WorkspaceContext, dir: Option<&str>) -> Result<Vec<FileEntry>, String> {
    if ctx.demo {
        return Ok(demo_files(dir.unwrap_or(".")));
    }
    let base = match dir {
        None | Some("") | Some(".") => ctx
            .resolve_guarded(".")
            .unwrap_or_else(|_| ctx.workdir.clone()),
        Some(d) => ctx.resolve_guarded(d)?,
    };
    if !base.is_dir() {
        return Err(format!("{}: not a directory", base.display()));
    }
    let mut entries = Vec::new();
    for e in std::fs::read_dir(&base).map_err(|e| format!("{}: {e}", base.display()))? {
        let e = e.map_err(|e| e.to_string())?;
        let meta = e.metadata().ok();
        let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
        entries.push(FileEntry {
            name: e.file_name().to_string_lossy().into_owned(),
            path: ctx.display_path(&e.path()),
            is_dir,
            size: meta.map(|m| m.len()).unwrap_or(0),
        });
        if entries.len() >= LIST_CAP {
            break;
        }
    }
    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(entries)
}

/// Read a text file, capped at [`READ_CAP`] bytes.
/// Returns `{path, text, size, truncated}`.
pub fn read_file(ctx: &WorkspaceContext, path: &str) -> Result<Value, String> {
    if ctx.demo {
        let (text, size) = demo_read(path)
            .ok_or_else(|| format!("{path}: no such demo file"))?;
        return Ok(json!({"path": path, "text": text, "size": size,
                         "truncated": false, "demo": true}));
    }
    let canon = ctx.resolve_guarded(path)?;
    let meta = std::fs::metadata(&canon).map_err(|e| format!("{path}: {e}"))?;
    if meta.is_dir() {
        return Err(format!("{path}: is a directory"));
    }
    let mut buf = Vec::new();
    std::fs::File::open(&canon)
        .map_err(|e| format!("{path}: {e}"))?
        .take((READ_CAP + 1) as u64)
        .read_to_end(&mut buf)
        .map_err(|e| format!("{path}: {e}"))?;
    if buf.contains(&0) {
        return Err(format!("{path}: binary file (not shown)"));
    }
    let truncated = buf.len() > READ_CAP;
    buf.truncate(READ_CAP);
    Ok(json!({
        "path": ctx.display_path(&canon),
        "text": String::from_utf8_lossy(&buf).into_owned(),
        "size": meta.len(),
        "truncated": truncated,
        "demo": false,
    }))
}

/// Run one fixed read-only git command in the workdir with a
/// timeout and output cap. Args are host-chosen; a user path is
/// only ever passed after `--` as a validated relative path.
fn run_git(ctx: &WorkspaceContext, args: &[&str]) -> Result<String, String> {
    let mut child = Command::new("git")
        .arg("--no-pager")
        .arg("-C")
        .arg(&ctx.workdir)
        .args(args)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("git: {e}"))?;
    let mut stdout = child.stdout.take().expect("piped stdout");
    let reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stdout
            .by_ref()
            .take((GIT_OUTPUT_CAP + 1) as u64)
            .read_to_end(&mut buf);
        buf
    });
    let deadline = Instant::now() + GIT_TIMEOUT;
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) if Instant::now() > deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("git: timed out (2s)".into());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(10)),
            Err(e) => return Err(format!("git: {e}")),
        }
    };
    let out = reader.join().unwrap_or_default();
    if !status.success() {
        let mut err = String::new();
        if let Some(mut stderr) = child.stderr.take() {
            let _ = stderr.read_to_string(&mut err);
        }
        let first = err.lines().next().unwrap_or("git failed").trim();
        return Err(format!("git: {first}"));
    }
    Ok(String::from_utf8_lossy(&out).into_owned())
}

/// `{branch, entries: [{path, status}], demo, error?}` — a
/// non-repo workdir is data, not an exception, so mods render it.
pub fn git_status(ctx: &WorkspaceContext) -> Value {
    if ctx.demo {
        return json!({
            "branch": "main", "demo": true,
            "entries": [
                {"path": "src/main.rs", "status": " M"},
                {"path": "README.md", "status": " M"},
                {"path": "notes/todo.md", "status": "??"},
            ],
        });
    }
    match run_git(ctx, &["status", "--porcelain=v1", "--branch"]) {
        Ok(text) => {
            let (branch, entries) = parse_git_status(&text);
            json!({"branch": branch, "entries": entries, "demo": false})
        }
        Err(e) => json!({"branch": null, "entries": [], "demo": false,
                         "error": e}),
    }
}

/// Parse `git status --porcelain=v1 --branch` output.
pub fn parse_git_status(text: &str) -> (Option<String>, Vec<Value>) {
    let mut branch = None;
    let mut entries = Vec::new();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("## ") {
            // "main...origin/main [ahead 1]" | "No commits yet on main"
            let name = rest
                .strip_prefix("No commits yet on ")
                .unwrap_or(rest)
                .split("...")
                .next()
                .unwrap_or("")
                .trim();
            if !name.is_empty() && name != "HEAD (no branch)" {
                branch = Some(name.to_string());
            }
        } else if line.len() >= 4 {
            let (status, path) = line.split_at(2);
            // Renames: "R  old -> new" — report the new path.
            let path = path.trim_start();
            let path = path.rsplit(" -> ").next().unwrap_or(path);
            entries.push(json!({"path": path, "status": status}));
        }
    }
    (branch, entries)
}

/// `{path, text, lines: [{kind, text}], truncated, demo}` where
/// kind is add/del/hunk/meta/context. `path` limits the diff to
/// one guarded file under the workdir.
pub fn git_diff(ctx: &WorkspaceContext, path: Option<&str>) -> Result<Value, String> {
    if ctx.demo {
        let text = demo_diff(path);
        return Ok(diff_json(path, &text, true));
    }
    let mut args = vec!["diff", "--no-color"];
    let rel;
    if let Some(p) = path.filter(|p| !p.is_empty()) {
        let canon = ctx.resolve_guarded(p)?;
        let root = std::fs::canonicalize(&ctx.workdir)
            .map_err(|e| format!("workdir: {e}"))?;
        rel = canon
            .strip_prefix(&root)
            .map_err(|_| format!("{p}: git diff only covers the workdir"))?
            .components()
            .map(|c| match c {
                Component::Normal(s) => s.to_string_lossy().into_owned(),
                _ => String::new(),
            })
            .collect::<Vec<_>>()
            .join("/");
        if rel.is_empty() || rel.starts_with('-') {
            return Err(format!("{p}: invalid diff path"));
        }
        args.push("--");
        args.push(&rel);
    }
    let text = run_git(ctx, &args)?;
    Ok(diff_json(path, &text, false))
}

fn diff_json(path: Option<&str>, text: &str, demo: bool) -> Value {
    let truncated = text.len() > READ_CAP;
    let mut cap = READ_CAP.min(text.len());
    while cap > 0 && !text.is_char_boundary(cap) {
        cap -= 1;
    }
    let capped = &text[..cap];
    let mut lines: Vec<Value> = capped
        .lines()
        .take(DIFF_LINE_CAP)
        .map(|l| json!({"kind": diff_line_kind(l), "text": l}))
        .collect();
    let line_truncated = capped.lines().count() > DIFF_LINE_CAP;
    if line_truncated {
        lines.push(json!({"kind": "meta",
            "text": format!("… diff truncated at {DIFF_LINE_CAP} lines")}));
    }
    json!({
        "path": path, "text": capped, "lines": lines,
        "truncated": truncated || line_truncated, "demo": demo,
    })
}

pub fn diff_line_kind(line: &str) -> &'static str {
    if line.starts_with("@@") {
        "hunk"
    } else if line.starts_with("+++") || line.starts_with("---")
        || line.starts_with("diff ") || line.starts_with("index ")
        || line.starts_with("new file") || line.starts_with("deleted file")
        || line.starts_with("rename ") || line.starts_with("similarity")
        || line.starts_with("Binary files")
    {
        "meta"
    } else if line.starts_with('+') {
        "add"
    } else if line.starts_with('-') {
        "del"
    } else {
        "context"
    }
}

// ---- demo fixture (deterministic, no real paths) ----

fn demo_files(dir: &str) -> Vec<FileEntry> {
    let entry = |name: &str, path: &str, is_dir: bool, size: u64| FileEntry {
        name: name.into(),
        path: path.into(),
        is_dir,
        size,
    };
    match dir.trim_matches('/') {
        "" | "." | "demo-workspace" => vec![
            entry("src", "src", true, 0),
            entry("notes", "notes", true, 0),
            entry("Cargo.toml", "Cargo.toml", false, 212),
            entry("README.md", "README.md", false, 486),
        ],
        "src" => vec![
            entry("lib.rs", "src/lib.rs", false, 640),
            entry("main.rs", "src/main.rs", false, 918),
        ],
        "notes" => vec![entry("todo.md", "notes/todo.md", false, 128)],
        _ => Vec::new(),
    }
}

fn demo_read(path: &str) -> Option<(String, u64)> {
    let text = match path.trim_start_matches("./") {
        "README.md" => "# demo-workspace\n\nA labelled demo fixture.\n\
                        Live mode shows the selected terminal's\n\
                        working directory instead.\n",
        "Cargo.toml" => "[package]\nname = \"demo-workspace\"\n\
                         version = \"0.1.0\"\nedition = \"2021\"\n",
        "src/main.rs" => "fn main() {\n    println!(\"hello from demo\");\n\
                          \n    // click a file, toggle diff\n}\n",
        "src/lib.rs" => "pub fn greeting() -> &'static str {\n    \"hello\"\n}\n",
        "notes/todo.md" => "- [ ] try the files-diff mod live\n\
                            - [x] snapshot in demo\n",
        _ => return None,
    };
    Some((text.to_string(), text.len() as u64))
}

fn demo_diff(path: Option<&str>) -> String {
    match path {
        Some("README.md") => "diff --git a/README.md b/README.md\n\
            --- a/README.md\n+++ b/README.md\n@@ -1,3 +1,4 @@\n \
            # demo-workspace\n \n+A labelled demo fixture.\n Live mode shows files.\n"
            .into(),
        Some("notes/todo.md") | Some("Cargo.toml") | Some("src/lib.rs") => {
            String::new()
        }
        _ => "diff --git a/src/main.rs b/src/main.rs\n\
            --- a/src/main.rs\n+++ b/src/main.rs\n@@ -1,3 +1,5 @@\n \
            fn main() {\n-    println!(\"hello\");\n\
            +    println!(\"hello from demo\");\n+\n\
            +    // click a file, toggle diff\n }\n"
            .into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_ctx() -> (PathBuf, WorkspaceContext) {
        let dir = std::env::temp_dir().join(format!(
            "rtui-workspace-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("README.md"), "# hi\n").unwrap();
        std::fs::write(dir.join("src/main.rs"), "fn main() {}\n").unwrap();
        std::fs::write(dir.join("big.txt"), "x".repeat(READ_CAP + 10)).unwrap();
        let ctx = WorkspaceContext {
            workdir: dir.clone(),
            source: "test".into(),
            demo: false,
            extra_roots: Vec::new(),
            terminal: Some("t1".into()),
        };
        (dir, ctx)
    }

    #[test]
    fn guard_blocks_traversal_and_absolute_escape() {
        let (dir, ctx) = temp_ctx();
        assert!(read_file(&ctx, "README.md").is_ok());
        assert!(read_file(&ctx, "src/../README.md").is_ok());
        let secret = dir.parent().unwrap().join("rtui-workspace-secret.txt");
        std::fs::write(&secret, "secret").unwrap();
        let err = read_file(&ctx, "../rtui-workspace-secret.txt").unwrap_err();
        std::fs::remove_file(&secret).ok();
        assert!(err.contains("outside"), "{err}");
        assert!(read_file(&ctx, "/etc/passwd").is_err());
        assert!(list_files(&ctx, Some("..")).is_err());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[cfg(unix)]
    #[test]
    fn guard_blocks_symlink_escape() {
        let (dir, ctx) = temp_ctx();
        std::os::unix::fs::symlink("/etc/passwd", dir.join("escape")).unwrap();
        assert!(read_file(&ctx, "escape").is_err());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn list_and_read_caps() {
        let (dir, ctx) = temp_ctx();
        let files = list_files(&ctx, None).unwrap();
        assert_eq!(files[0].name, "src"); // dirs first
        assert!(files.iter().any(|f| f.path == "README.md" && !f.is_dir));
        let big = read_file(&ctx, "big.txt").unwrap();
        assert_eq!(big["truncated"], true);
        assert_eq!(big["text"].as_str().unwrap().len(), READ_CAP);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn git_status_and_diff_parsing() {
        let (branch, entries) = parse_git_status(
            "## main...origin/main [ahead 1]\n M src/main.rs\n\
             ?? notes/todo.md\nR  old.rs -> new.rs\n",
        );
        assert_eq!(branch.as_deref(), Some("main"));
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0]["status"], " M");
        assert_eq!(entries[2]["path"], "new.rs");
        assert_eq!(diff_line_kind("+added"), "add");
        assert_eq!(diff_line_kind("-gone"), "del");
        assert_eq!(diff_line_kind("@@ -1 +1 @@"), "hunk");
        assert_eq!(diff_line_kind("+++ b/x"), "meta");
        assert_eq!(diff_line_kind(" ctx"), "context");
    }

    #[test]
    fn git_status_and_diff_real_repo() {
        let (dir, ctx) = temp_ctx();
        let git = |args: &[&str]| {
            std::process::Command::new("git")
                .arg("-C").arg(&dir)
                .args(["-c", "user.email=t@example.com",
                       "-c", "user.name=t"])
                .args(args)
                .output()
                .unwrap()
        };
        if !git(&["init", "-q", "-b", "main"]).status.success() {
            std::fs::remove_dir_all(&dir).ok();
            return; // no git on this machine; parsing is covered
        }
        assert!(git(&["add", "README.md"]).status.success());
        assert!(git(&["commit", "-qm", "init"]).status.success());
        std::fs::write(dir.join("README.md"), "# hi\nchanged\n").unwrap();
        let status = git_status(&ctx);
        assert_eq!(status["branch"], "main", "{status}");
        assert!(status["entries"].as_array().unwrap().iter()
            .any(|e| e["path"] == "README.md"), "{status}");
        let diff = git_diff(&ctx, Some("README.md")).unwrap();
        assert!(diff["lines"].as_array().unwrap().iter()
            .any(|l| l["kind"] == "add"
                && l["text"].as_str().unwrap().contains("changed")),
            "{diff}");
        // Diff path escape is rejected before git ever runs.
        assert!(git_diff(&ctx, Some("/etc/passwd")).is_err());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn demo_fixture_never_touches_disk() {
        let ctx = WorkspaceContext::from_data(&crate::HerdrData::default());
        assert!(ctx.demo);
        assert_eq!(workdir_json(&ctx)["path"], "demo-workspace");
        assert!(list_files(&ctx, None)
            .unwrap()
            .iter()
            .any(|f| f.path == "src"));
        assert!(read_file(&ctx, "src/main.rs").unwrap()["text"]
            .as_str()
            .unwrap()
            .contains("demo"));
        assert_eq!(git_status(&ctx)["branch"], "main");
        let diff = git_diff(&ctx, Some("src/main.rs")).unwrap();
        assert!(diff["lines"].as_array().unwrap().iter()
            .any(|l| l["kind"] == "add"));
        // Envelope shape for the JS wrapper.
        let env: Value =
            serde_json::from_str(&host_call(&ctx, "workdir", None)).unwrap();
        assert_eq!(env["ok"], true);
        let env: Value = serde_json::from_str(
            &host_call(&ctx, "readFile", Some("../secret")),
        )
        .unwrap();
        assert_eq!(env["ok"], false);
    }
}
