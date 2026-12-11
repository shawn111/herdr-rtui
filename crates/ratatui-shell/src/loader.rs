//! Mod loading + hot reload (mtime polling; no watcher daemon, no
//! extra dependency — cheap on small machines).
//!
//! MOD FORMAT — `mod.js` default-exports a UI tree. With the default
//! `quickjs` feature it is real JavaScript evaluated by QuickJS
//! (rquickjs), with builder globals mirroring gpui-shell names:
//!
//! ```js
//! const rows = herdr.terminals().map(t => [t.label, t.detail]);
//! export default v_flex([
//!   text(herdr.live() ? "live" : "demo: " + herdr.source()),
//!   table([["terminal","detail"], ...rows]),
//!   button("Refresh", "refresh"),
//! ]);
//! ```
//!
//! The `herdr` global carries the host's current herdr-core
//! snapshot: `herdr.terminals()` / `herdr.machines()` return
//! `[{label, detail}, ...]`, `herdr.source()` a string, and
//! `herdr.live()` whether that data is live or demo. It is refreshed
//! when the host passes new data to the watcher (load/reload/refresh).
//! Button `on_click` names are dispatched by the host on mouse click
//! (see `render::Hitbox`).
//!
//! A plain JSON object as the default export also works, and is the
//! only form supported with `--no-default-features` (no C compiler
//! needed then; the extractor is brace-based, so no `{`/`}` in
//! strings in that mode).
//!
//! NOT YET: `import ... from "herdr"` / `"gpui-shell"` syntax, async
//! mods. Those are the compat-adapter step; builders and `herdr`
//! here are globals, not imports.

use crate::{HerdrData, UiNode};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub fn parse_mod_source(src: &str) -> Result<UiNode, String> {
    parse_mod_source_with(src, &HerdrData::default())
}

/// Like [`parse_mod_source`], with `data` exposed to JS mods as the
/// `herdr` global. JSON-tree mods ignore it, so the
/// `--no-default-features` path keeps working unchanged.
pub fn parse_mod_source_with(src: &str, data: &HerdrData) -> Result<UiNode, String> {
    #[cfg(feature = "quickjs")]
    match parse_with_quickjs(src, data) {
        Ok(node) => return Ok(node),
        Err(js_err) => {
            // Fall back to the JSON-tree subset, but keep the JS error
            // visible if that fails too.
            return parse_json_tree(src)
                .map_err(|json_err| format!("{js_err}; fallback: {json_err}"));
        }
    }
    #[cfg(not(feature = "quickjs"))]
    {
        let _ = data;
        parse_json_tree(src)
    }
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
globalThis.herdr = (() => {
  const d = globalThis.__herdr_data || {};
  const copy = rows => (rows || []).map(r => ({label: String(r.label ?? ""), detail: String(r.detail ?? "")}));
  return {
    terminals: () => copy(d.terminals),
    machines: () => copy(d.machines),
    source: () => String(d.source ?? ""),
    live: () => !!d.live,
  };
})();
"#;

#[cfg(feature = "quickjs")]
fn parse_with_quickjs(src: &str, data: &HerdrData) -> Result<UiNode, String> {
    // MVP module shim: `export default X` -> `globalThis.__tree = X`.
    // Real ES-module imports are a later step (see crate docs).
    let body = src
        .replace("export default", "globalThis.__tree =")
        .replace("export const tree", "globalThis.__tree");
    let runtime = rquickjs::Runtime::new().map_err(|e| format!("mod: quickjs: {e}"))?;
    let context = rquickjs::Context::full(&runtime).map_err(|e| format!("mod: quickjs: {e}"))?;
    let data_json = serde_json::to_string(data).map_err(|e| format!("mod: herdr data: {e}"))?;
    let json: String = context.with(|ctx| {
        ctx.eval::<(), _>(format!("globalThis.__herdr_data = {data_json};").as_str())
            .map_err(|e| e.to_string())?;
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
    load_mod_with(path, &HerdrData::default())
}

pub fn load_mod_with(path: &Path, data: &HerdrData) -> Result<UiNode, String> {
    let src = std::fs::read_to_string(path)
        .map_err(|e| format!("mod: cannot read {}: {e}", path.display()))?;
    parse_mod_source_with(&src, data)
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
    data: HerdrData,
}

impl ModWatcher {
    pub fn new(path: PathBuf) -> Result<Self, String> {
        Self::new_with(path, HerdrData::default())
    }

    pub fn new_with(path: PathBuf, data: HerdrData) -> Result<Self, String> {
        let node = load_mod_with(&path, &data)?;
        Ok(ModWatcher {
            seen: mtime(&path),
            path,
            node,
            reloads: 0,
            last_error: None,
            data,
        })
    }

    /// Replace the `herdr` snapshot data and re-evaluate the mod
    /// with it (host refresh). Keeps the last good tree on error.
    /// Returns true if the tree was re-evaluated successfully.
    pub fn set_data(&mut self, data: HerdrData) -> bool {
        self.data = data;
        match load_mod_with(&self.path, &self.data) {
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

    pub fn data(&self) -> &HerdrData {
        &self.data
    }

    /// Returns true if the tree was reloaded.
    pub fn poll(&mut self) -> bool {
        let now = mtime(&self.path);
        if now.is_none() || now == self.seen {
            return false;
        }
        self.seen = now;
        match load_mod_with(&self.path, &self.data) {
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

    #[cfg(feature = "quickjs")]
    #[test]
    fn herdr_binding_data_reaches_js_mod() {
        use crate::HerdrEntry;
        let data = HerdrData {
            source: "demo data (test)".into(),
            live: false,
            terminals: vec![
                HerdrEntry::new("t1 claude", "working (demo)"),
                HerdrEntry::new("t2 codex", "blocked (demo)"),
            ],
            machines: vec![HerdrEntry::new("this machine", "demo")],
        };
        let n = parse_mod_source_with(
            "export default v_flex([\n\
               text(herdr.live() ? 'live' : herdr.source()),\n\
               table([['terminal','detail'], ...herdr.terminals().map(t => [t.label, t.detail])]),\n\
               list(herdr.machines().map(m => m.label)),\n\
             ]);",
            &data,
        )
        .unwrap();
        assert_eq!(n.children[0].text.as_deref(), Some("demo data (test)"));
        assert_eq!(n.children[1].rows[1], vec!["t1 claude", "working (demo)"]);
        assert_eq!(n.children[1].rows[2], vec!["t2 codex", "blocked (demo)"]);
        assert_eq!(n.children[2].items, vec!["this machine"]);

        // Live flag + empty data are visible to mods too, and a mod
        // written defensively (typeof check) still loads.
        let live = HerdrData { live: true, source: "hc connected".into(), ..Default::default() };
        let n = parse_mod_source_with(
            "export default text(typeof herdr !== 'undefined' && herdr.live() ? herdr.source() : 'fallback');",
            &live,
        )
        .unwrap();
        assert_eq!(n.text.as_deref(), Some("hc connected"));
    }

    #[cfg(feature = "quickjs")]
    #[test]
    fn watcher_set_data_reevaluates_mod() {
        use crate::HerdrEntry;
        let dir = std::env::temp_dir().join(format!("rtui-test-data-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("mod.js");
        std::fs::write(
            &p,
            "export default list(herdr.terminals().map(t => t.label));",
        )
        .unwrap();
        let mut w = ModWatcher::new_with(p, HerdrData::default()).unwrap();
        assert!(w.node.items.is_empty());
        let data = HerdrData {
            terminals: vec![HerdrEntry::new("t9", "working")],
            ..Default::default()
        };
        assert!(w.set_data(data));
        assert_eq!(w.node.items, vec!["t9"]);
        assert_eq!(w.data().terminals.len(), 1);
        std::fs::remove_dir_all(&dir).ok();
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
