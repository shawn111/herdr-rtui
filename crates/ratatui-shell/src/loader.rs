//! Mod loading + hot reload (mtime polling; no watcher daemon, no
//! extra dependency — cheap on small machines).
//!
//! MOD FORMAT — `mod.js` default-exports a UI tree. With the default
//! `quickjs` feature it is real JavaScript evaluated by QuickJS
//! (rquickjs), with builder globals mirroring gpui-shell names:
//!
//! ```js
//! const rows = [["t1","working"],["t2","blocked"]];
//! export default v_flex([
//!   text("hello"),
//!   table([["id","status"], ...rows]),
//!   button("Refresh", "refresh"),
//! ]);
//! ```
//!
//! A plain JSON object as the default export also works, and is the
//! only form supported with `--no-default-features` (no C compiler
//! needed then; the extractor is brace-based, so no `{`/`}` in
//! strings in that mode).
//!
//! NOT YET: `import ... from "herdr"` / `"gpui-shell"`, async mods,
//! click dispatch, live `agents()`/`terminals()` bindings. Those are
//! the compat-adapter step; builders here are globals, not imports.

use crate::UiNode;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub fn parse_mod_source(src: &str) -> Result<UiNode, String> {
    #[cfg(feature = "quickjs")]
    match parse_with_quickjs(src) {
        Ok(node) => return Ok(node),
        Err(js_err) => {
            // Fall back to the JSON-tree subset, but keep the JS error
            // visible if that fails too.
            return parse_json_tree(src)
                .map_err(|json_err| format!("{js_err}; fallback: {json_err}"));
        }
    }
    #[cfg(not(feature = "quickjs"))]
    parse_json_tree(src)
}

fn parse_json_tree(src: &str) -> Result<UiNode, String> {
    let start = src.find('{').ok_or("mod: no JSON object found")?;
    let end = src.rfind('}').ok_or("mod: no closing } found")?;
    if end <= start {
        return Err("mod: malformed object".into());
    }
    serde_json::from_str(&src[start..=end])
        .map_err(|e| format!("mod: invalid tree JSON: {e}"))
}

/// Builder globals injected before the mod runs. They return plain
/// objects in exactly the [`UiNode`] JSON shape.
#[cfg(feature = "quickjs")]
const PRELUDE: &str = r#"
globalThis.v_flex = (children, o={}) => ({type:"v_flex", children, ...o});
globalThis.h_flex = (children, o={}) => ({type:"h_flex", children, ...o});
globalThis.div = (children, o={}) => ({type:"div", children, ...o});
globalThis.text = (text, o={}) => ({type:"text", text:String(text), ...o});
globalThis.paragraph = (text, o={}) => ({type:"paragraph", text:String(text), ...o});
globalThis.button = (text, on_click, o={}) => ({type:"button", text:String(text), on_click, ...o});
globalThis.list = (items, o={}) => ({type:"list", items:items.map(String), ...o});
globalThis.table = (rows, o={}) => ({type:"table", rows:rows.map(r=>r.map(String)), ...o});
"#;

#[cfg(feature = "quickjs")]
fn parse_with_quickjs(src: &str) -> Result<UiNode, String> {
    // MVP module shim: `export default X` -> `globalThis.__tree = X`.
    // Real ES-module imports are a later step (see crate docs).
    let body = src
        .replace("export default", "globalThis.__tree =")
        .replace("export const tree", "globalThis.__tree");
    let runtime = rquickjs::Runtime::new().map_err(|e| format!("mod: quickjs: {e}"))?;
    let context = rquickjs::Context::full(&runtime).map_err(|e| format!("mod: quickjs: {e}"))?;
    let json: String = context.with(|ctx| {
        ctx.eval::<(), _>(PRELUDE).map_err(|e| e.to_string())?;
        ctx.eval::<(), _>(body.as_str()).map_err(|e| e.to_string())?;
        ctx.eval::<String, _>(
            "if (globalThis.__tree === undefined) throw new Error('mod: no default export');\
             JSON.stringify(globalThis.__tree)",
        )
        .map_err(|e| e.to_string())
    })
    .map_err(|e| format!("mod: JS error: {e}"))?;
    serde_json::from_str(&json).map_err(|e| format!("mod: JS tree is not a UiNode: {e}"))
}

pub fn load_mod(path: &Path) -> Result<UiNode, String> {
    let src = std::fs::read_to_string(path)
        .map_err(|e| format!("mod: cannot read {}: {e}", path.display()))?;
    parse_mod_source(&src)
}

fn mtime(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// Watches one mod file. Call `poll()` each frame/tick; it reloads
/// only when mtime changes, and keeps the last good tree on error.
pub struct ModWatcher {
    pub path: PathBuf,
    pub node: UiNode,
    pub reloads: u64,
    pub last_error: Option<String>,
    seen: Option<SystemTime>,
}

impl ModWatcher {
    pub fn new(path: PathBuf) -> Result<Self, String> {
        let node = load_mod(&path)?;
        Ok(ModWatcher {
            seen: mtime(&path),
            path,
            node,
            reloads: 0,
            last_error: None,
        })
    }

    /// Returns true if the tree was reloaded.
    pub fn poll(&mut self) -> bool {
        let now = mtime(&self.path);
        if now.is_none() || now == self.seen {
            return false;
        }
        self.seen = now;
        match load_mod(&self.path) {
            Ok(node) => {
                self.node = node;
                self.reloads += 1;
                self.last_error = None;
                true
            }
            Err(e) => {
                self.last_error = Some(e);
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_default_export() {
        let n = parse_mod_source(
            "// hi\nexport default {\"type\":\"v_flex\",\"children\":[{\"type\":\"text\",\"text\":\"hi\"}]};",
        )
        .unwrap();
        assert_eq!(n.kind, "v_flex");
        assert_eq!(n.count(), 2);
    }

    #[cfg(feature = "quickjs")]
    #[test]
    fn evaluates_real_js_with_builders() {
        let n = parse_mod_source(
            "const rows=[['t1','working']]; export default v_flex([text('hi'), table([['id','s'],...rows])]);",
        )
        .unwrap();
        assert_eq!(n.children[1].rows[1], vec!["t1", "working"]);
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_mod_source("no object here").is_err());
        assert!(parse_mod_source("{not json}").is_err());
    }

    #[test]
    fn watcher_reloads_on_change_and_keeps_last_good() {
        let dir = std::env::temp_dir().join(format!("rtui-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("mod.js");
        std::fs::write(&p, r#"export default {"type":"text","text":"one"}"#).unwrap();
        let mut w = ModWatcher::new(p.clone()).unwrap();
        assert!(!w.poll());
        // Ensure a distinct mtime even on coarse filesystems.
        std::thread::sleep(std::time::Duration::from_millis(1100));
        std::fs::write(&p, r#"export default {"type":"text","text":"two"}"#).unwrap();
        assert!(w.poll());
        assert_eq!(w.node.text.as_deref(), Some("two"));
        assert_eq!(w.reloads, 1);
        std::fs::remove_dir_all(&dir).ok();
    }
}
