//! Mod loading + hot reload (mtime polling; no watcher daemon, no
//! extra dependency — cheap on small machines).
//!
//! MOD FORMAT — `mod.js` is a real ES module, evaluated by QuickJS
//! (rquickjs, default feature), default-exporting a UI tree:
//!
//! ```js
//! import { terminals, live, source } from "herdr";
//! import { v_flex, text, table, button } from "ratatui-shell";
//! import { helper } from "./helper.js"; // relative to the mod file
//!
//! const rows = terminals().map(t => [t.label, t.detail]);
//! export default v_flex([
//!   text(live() ? "live" : "demo: " + source()),
//!   table([["terminal", "detail"], ...rows]),
//!   button("Refresh", "refresh"),
//! ]);
//! ```
//!
//! Virtual modules provided by the host:
//! - `"herdr"` — named exports `terminals` / `machines` / `source` /
//!   `live` / `selected` / `focused`, plus a default export object
//!   with the same. They read the host's current herdr-core
//!   snapshot (`terminals()` -> `[{label, detail, address,
//!   output}, ...]`; `output` is recent output lines for
//!   `pty_pane`, `selected()` the sidebar-selected address).
//! - `"ratatui-shell"` — the builder functions (`v_flex`, `h_flex`,
//!   `div`, `text`, `paragraph`, `button`, `list`, `table`,
//!   `pty_pane`) as named
//!   exports, plus a default export object with all of them.
//! - `"gpui-kit"` and `"gpui-base"` — aliases exporting the same
//!   builders, so mods written herdr-app style resolve here too.
//!   (Builder *names* match; pixel-ish style values are still
//!   interpreted as terminal cells — see crate docs.)
//!
//! Relative imports (`./helper.js`, `../shared.js`) resolve from the
//! importing file's directory on disk. Only `.js` / `.mjs` files are
//! loaded (an extensionless specifier tries `.js`, then `.mjs`).
//! Any other bare specifier is an error naming the module. Loaded
//! files are tracked, so editing an imported helper hot-reloads the
//! mod just like editing the mod itself; the last good tree is kept
//! on any load error (unknown module, missing file, syntax error).
//!
//! Backwards compatible: builder globals (`v_flex`, …) and the
//! `herdr` global are still injected, so pre-import mods keep
//! working, and a plain JSON object as the default export also
//! works — that JSON-tree form is the only one supported with
//! `--no-default-features` (no C compiler needed then; the
//! extractor is brace-based, so no `{`/`}` in strings in that mode,
//! and imports are not available there).
//!
//! Each load runs in a fresh QuickJS runtime, so module state never
//! caches stale `herdr` data across a host refresh (`set_data`
//! re-evaluates the whole module graph). There are no async host
//! APIs or timers: top-level `await` only completes if it settles
//! through the QuickJS job queue alone (e.g. `await
//! Promise.resolve()`); a mod still pending after that is reported
//! as a load error rather than hanging. Async mods remain a later
//! step.

use crate::{HerdrData, UiNode};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub fn parse_mod_source(src: &str) -> Result<UiNode, String> {
    parse_mod_source_with(src, &HerdrData::default())
}

/// Like [`parse_mod_source`], with `data` exposed to JS mods via the
/// `"herdr"` module and the `herdr` global. JSON-tree mods ignore
/// it, so the `--no-default-features` path keeps working unchanged.
/// Relative imports in a bare source string resolve against the
/// current directory; prefer [`load_mod_with`] for file mods.
pub fn parse_mod_source_with(src: &str, data: &HerdrData) -> Result<UiNode, String> {
    parse_tracked(src, data, None).map(|(node, _deps)| node)
}

/// Parse and also return every file the module graph loaded
/// (entry file first, then relative imports), for hot reload.
fn parse_tracked(
    src: &str,
    data: &HerdrData,
    entry: Option<&Path>,
) -> Result<(UiNode, Vec<PathBuf>), String> {
    #[cfg(feature = "quickjs")]
    match parse_with_quickjs(src, data, entry) {
        Ok(done) => return Ok(done),
        Err(js_err) => {
            // Import-using mods get the JS/module error as-is: the
            // JSON-tree fallback would only mask it. Plain mods
            // still fall back, keeping the JS error visible if the
            // fallback fails too.
            if has_imports(src) {
                return Err(js_err);
            }
            return parse_json_tree(src)
                .map(|node| (node, entry_deps(entry)))
                .map_err(|json_err| format!("{js_err}; fallback: {json_err}"));
        }
    }
    #[cfg(not(feature = "quickjs"))]
    {
        let _ = data;
        if has_imports(src) {
            return Err(
                "mod: import syntax needs the quickjs feature; \
                 this build only supports JSON-tree mods"
                    .into(),
            );
        }
        parse_json_tree(src).map(|node| (node, entry_deps(entry)))
    }
}

fn entry_deps(entry: Option<&Path>) -> Vec<PathBuf> {
    entry.map(|p| vec![p.to_path_buf()]).unwrap_or_default()
}

/// Cheap scan for import statements (static or dynamic). Only used
/// to decide error reporting / the no-quickjs message, never to
/// decide whether code runs — QuickJS parses the real thing.
fn has_imports(src: &str) -> bool {
    src.lines().any(|line| {
        let t = line.trim_start();
        t.starts_with("import ")
            || t.starts_with("import{")
            || t.starts_with("import\"")
            || t.starts_with("import'")
            || t.starts_with("import(")
            || t.starts_with("export ") && t.contains(" from ")
    })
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

/// Builder + `herdr` globals injected before the mod runs, for
/// backwards compatibility with pre-import mods. They return plain
/// objects in exactly the [`UiNode`] JSON shape. The virtual
/// modules below delegate to these same globals, so imported and
/// global styles can be mixed in one mod.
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
// pty_pane() | pty_pane("t1") | pty_pane({terminal:"t1", title, scroll, ...})
// No terminal = host-selected, else first. Output lines are copied
// from the host snapshot at evaluation time (refresh re-evaluates).
globalThis.pty_pane = (arg, o={}) => {
  const opts = (arg && typeof arg === "object") ? {...arg, ...o} : {...o};
  const d = globalThis.__herdr_data || {};
  const terms = d.terminals || [];
  const wanted = (typeof arg === "string" ? arg : opts.terminal) || d.selected || (terms[0] && (terms[0].address || terms[0].label)) || "";
  const term = terms.find(t => t.address === wanted || t.label === wanted)
    || terms.find(t => t.label && t.label.startsWith(wanted + " "));
  const {terminal: _t, ...rest} = opts;
  return {type:"pty_pane", terminal: term ? (term.address || term.label) : String(wanted),
          lines: term && term.output ? term.output.map(String) : [],
          focused: !!d.focused && !!term && (term.address || term.label) === d.selected,
          ...rest};
};
globalThis.herdr = (() => {
  const d = globalThis.__herdr_data || {};
  const copy = rows => (rows || []).map(r => ({
    label: String(r.label ?? ""), detail: String(r.detail ?? ""),
    address: String(r.address ?? ""),
    output: (r.output || []).map(String),
  }));
  return {
    terminals: () => copy(d.terminals),
    machines: () => copy(d.machines),
    source: () => String(d.source ?? ""),
    live: () => !!d.live,
    selected: () => d.selected ?? null,
    focused: () => !!d.focused,
  };
})();
"#;

/// Source of the virtual `"herdr"` module. Functions delegate to the
/// `herdr` global at call time, so they always see this load's
/// snapshot data.
#[cfg(feature = "quickjs")]
const HERDR_MODULE: &str = r#"
export const terminals = () => globalThis.herdr.terminals();
export const machines = () => globalThis.herdr.machines();
export const source = () => globalThis.herdr.source();
export const live = () => globalThis.herdr.live();
export const selected = () => globalThis.herdr.selected();
export const focused = () => globalThis.herdr.focused();
export default { terminals, machines, source, live, selected, focused };
"#;

/// Source of the virtual builder modules (`"ratatui-shell"` and the
/// `"gpui-kit"` / `"gpui-base"` aliases).
#[cfg(feature = "quickjs")]
const BUILDERS_MODULE: &str = r#"
export const v_flex = globalThis.v_flex;
export const h_flex = globalThis.h_flex;
export const div = globalThis.div;
export const text = globalThis.text;
export const paragraph = globalThis.paragraph;
export const button = globalThis.button;
export const list = globalThis.list;
export const table = globalThis.table;
export const pty_pane = globalThis.pty_pane;
export default { v_flex, h_flex, div, text, paragraph, button, list, table, pty_pane };
"#;

#[cfg(feature = "quickjs")]
const VIRTUAL_MODULES: &[&str] = &["herdr", "ratatui-shell", "gpui-kit", "gpui-base"];

/// Resolve a relative specifier against the importing module's
/// path. Returns the canonical file path. Only `.js` / `.mjs`
/// files load; an extensionless specifier tries `.js`, then `.mjs`.
#[cfg(feature = "quickjs")]
fn resolve_relative(base: &str, name: &str) -> Result<PathBuf, String> {
    let base_dir = Path::new(base)
        .parent()
        .map(|p| p.to_path_buf())
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| PathBuf::from("."));
    let joined = base_dir.join(name);
    let candidates: Vec<PathBuf> = match joined.extension().and_then(|e| e.to_str()) {
        Some("js") | Some("mjs") => vec![joined.clone()],
        Some(other) => {
            return Err(format!(
                "only .js/.mjs modules can be imported, not .{other} ({})",
                joined.display()
            ))
        }
        None => vec![joined.with_extension("js"), joined.with_extension("mjs")],
    };
    for cand in &candidates {
        if let Ok(canon) = std::fs::canonicalize(cand) {
            if canon.is_file() {
                return Ok(canon);
            }
        }
    }
    Err(format!(
        "cannot find module file {} (imported as \"{name}\")",
        candidates[0].display()
    ))
}

#[cfg(feature = "quickjs")]
struct ModResolver;

#[cfg(feature = "quickjs")]
impl rquickjs::loader::Resolver for ModResolver {
    fn resolve<'js>(
        &mut self,
        _ctx: &rquickjs::Ctx<'js>,
        base: &str,
        name: &str,
    ) -> rquickjs::Result<String> {
        if VIRTUAL_MODULES.contains(&name) {
            return Ok(name.to_string());
        }
        if name.starts_with("./") || name.starts_with("../") {
            return resolve_relative(base, name).map(|p| p.to_string_lossy().into_owned()).map_err(
                |msg| rquickjs::Error::new_resolving_message(base, name, msg),
            );
        }
        Err(rquickjs::Error::new_resolving_message(
            base,
            name,
            format!(
                "unknown module \"{name}\"; available: {} and relative ./ ../ .js files",
                VIRTUAL_MODULES
                    .iter()
                    .map(|m| format!("\"{m}\""))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        ))
    }
}

#[cfg(feature = "quickjs")]
struct ModLoader {
    /// Files read from disk, shared with the caller for hot reload.
    loaded: std::rc::Rc<std::cell::RefCell<Vec<PathBuf>>>,
}

#[cfg(feature = "quickjs")]
impl rquickjs::loader::Loader for ModLoader {
    fn load<'js>(
        &mut self,
        ctx: &rquickjs::Ctx<'js>,
        name: &str,
    ) -> rquickjs::Result<rquickjs::Module<'js, rquickjs::module::Declared>> {
        let source: &str = match name {
            "herdr" => HERDR_MODULE,
            "ratatui-shell" | "gpui-kit" | "gpui-base" => BUILDERS_MODULE,
            path => {
                // Resolved relative import: name is a canonical path.
                let src = std::fs::read_to_string(path).map_err(|e| {
                    rquickjs::Error::new_loading_message(name, format!("cannot read: {e}"))
                })?;
                self.loaded.borrow_mut().push(PathBuf::from(path));
                return rquickjs::Module::declare(ctx.clone(), name, src);
            }
        };
        rquickjs::Module::declare(ctx.clone(), name, source)
    }
}

#[cfg(feature = "quickjs")]
fn parse_with_quickjs(
    src: &str,
    data: &HerdrData,
    entry: Option<&Path>,
) -> Result<(UiNode, Vec<PathBuf>), String> {
    use rquickjs::CatchResultExt;

    let runtime = rquickjs::Runtime::new().map_err(|e| format!("mod: quickjs: {e}"))?;
    let loaded = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    runtime.set_loader(
        ModResolver,
        ModLoader { loaded: loaded.clone() },
    );
    let context = rquickjs::Context::full(&runtime).map_err(|e| format!("mod: quickjs: {e}"))?;
    let data_json = serde_json::to_string(data).map_err(|e| format!("mod: herdr data: {e}"))?;
    // Entry module name is its (canonical) file path, so relative
    // imports resolve from its directory. Bare source strings get a
    // placeholder name in the current directory.
    let entry_name = match entry {
        Some(p) => std::fs::canonicalize(p)
            .unwrap_or_else(|_| p.to_path_buf())
            .to_string_lossy()
            .into_owned(),
        None => "mod.js".to_string(),
    };
    let json: String = context
        .with(|ctx| -> Result<String, String> {
            let fail = |e: rquickjs::CaughtError| format!("mod: JS error: {e}");
            ctx.eval::<(), _>(format!("globalThis.__herdr_data = {data_json};").as_str())
                .catch(&ctx)
                .map_err(fail)?;
            ctx.eval::<(), _>(PRELUDE).catch(&ctx).map_err(fail)?;
            let module = rquickjs::Module::declare(ctx.clone(), entry_name.as_str(), src)
                .catch(&ctx)
                .map_err(fail)?;
            let (module, promise) = module.eval().catch(&ctx).map_err(fail)?;
            // Drives the job queue; a mod still pending after that
            // (top-level await on something that never settles) is a
            // load error, not a hang.
            promise.finish::<()>().catch(&ctx).map_err(|e| match e {
                rquickjs::CaughtError::Error(rquickjs::Error::WouldBlock) => {
                    "mod: JS error: module did not finish evaluating \
                     (top-level await / async mods are not supported yet)"
                        .to_string()
                }
                other => fail(other),
            })?;
            let ns = module.namespace().catch(&ctx).map_err(fail)?;
            let tree: rquickjs::Value = ns.get("default").catch(&ctx).map_err(fail)?;
            let tree = if tree.is_undefined() {
                // Pre-module mods sometimes used `export const tree`.
                ns.get("tree").catch(&ctx).map_err(fail)?
            } else {
                tree
            };
            if tree.is_undefined() {
                return Err("mod: JS error: mod has no default export".into());
            }
            ctx.globals().set("__tree", tree).catch(&ctx).map_err(fail)?;
            ctx.eval::<String, _>("JSON.stringify(globalThis.__tree)")
                .catch(&ctx)
                .map_err(fail)
        })
        .map_err(|e| e)?;
    let node: UiNode =
        serde_json::from_str(&json).map_err(|e| format!("mod: JS tree is not a UiNode: {e}"))?;
    let mut deps = entry_deps(entry);
    for p in loaded.borrow().iter() {
        if !deps.contains(p) {
            deps.push(p.clone());
        }
    }
    Ok((node, deps))
}

pub fn load_mod(path: &Path) -> Result<UiNode, String> {
    load_mod_with(path, &HerdrData::default())
}

pub fn load_mod_with(path: &Path, data: &HerdrData) -> Result<UiNode, String> {
    load_mod_tracked(path, data).map(|(node, _deps)| node)
}

fn load_mod_tracked(path: &Path, data: &HerdrData) -> Result<(UiNode, Vec<PathBuf>), String> {
    let src = std::fs::read_to_string(path)
        .map_err(|e| format!("mod: cannot read {}: {e}", path.display()))?;
    parse_tracked(&src, data, Some(path))
}

fn mtime(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// Watches one mod file plus every file it imports (relative
/// imports). Call `poll()` each frame/tick; it reloads only when a
/// watched file's mtime changes, and keeps the last good tree on
/// error.
pub struct ModWatcher {
    pub path: PathBuf,
    pub node: UiNode,
    pub reloads: u64,
    pub last_error: Option<String>,
    /// Watched files (mod first, then imported helpers) with the
    /// mtime last seen for each.
    seen: Vec<(PathBuf, Option<SystemTime>)>,
    data: HerdrData,
}

impl ModWatcher {
    pub fn new(path: PathBuf) -> Result<Self, String> {
        Self::new_with(path, HerdrData::default())
    }

    pub fn new_with(path: PathBuf, data: HerdrData) -> Result<Self, String> {
        let (node, deps) = load_mod_tracked(&path, &data)?;
        Ok(ModWatcher {
            seen: watch_list(&path, &deps),
            path,
            node,
            reloads: 0,
            last_error: None,
            data,
        })
    }

    /// Files currently watched for hot reload (mod + imports).
    pub fn watched_files(&self) -> Vec<PathBuf> {
        self.seen.iter().map(|(p, _)| p.clone()).collect()
    }

    /// Replace the `herdr` snapshot data and re-evaluate the mod
    /// with it (host refresh). Keeps the last good tree on error.
    /// Returns true if the tree was re-evaluated successfully.
    pub fn set_data(&mut self, data: HerdrData) -> bool {
        self.data = data;
        self.reload()
    }

    pub fn data(&self) -> &HerdrData {
        &self.data
    }

    /// Returns true if the tree was reloaded.
    pub fn poll(&mut self) -> bool {
        let changed = self
            .seen
            .iter()
            .any(|(p, seen)| mtime(p) != *seen);
        if !changed {
            return false;
        }
        self.reload()
    }

    fn reload(&mut self) -> bool {
        match load_mod_tracked(&self.path, &self.data) {
            Ok((node, deps)) => {
                self.node = node;
                self.reloads += 1;
                self.last_error = None;
                self.seen = watch_list(&self.path, &deps);
                true
            }
            Err(e) => {
                self.last_error = Some(e);
                // Record current mtimes so the same broken state is
                // not retried every tick; the next edit (to the mod
                // or a watched helper) triggers a fresh attempt.
                for (p, seen) in &mut self.seen {
                    *seen = mtime(p);
                }
                false
            }
        }
    }
}

fn watch_list(entry: &Path, deps: &[PathBuf]) -> Vec<(PathBuf, Option<SystemTime>)> {
    let mut files = vec![entry.to_path_buf()];
    for d in deps {
        // Entry may appear again canonicalised; compare loosely by
        // canonical form when possible.
        let dup = files.iter().any(|f| {
            f == d
                || std::fs::canonicalize(f).ok().as_deref() == Some(d.as_path())
        });
        if !dup {
            files.push(d.clone());
        }
    }
    files.into_iter().map(|p| {
        let seen = mtime(&p);
        (p, seen)
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir()
            .join(format!("rtui-test-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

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
        // Old global style, no imports: must keep working.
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
            ..Default::default()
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
    fn imports_herdr_and_ratatui_shell() {
        use crate::HerdrEntry;
        let data = HerdrData {
            source: "demo data (test)".into(),
            live: false,
            terminals: vec![HerdrEntry::new("t1 claude", "working (demo)")],
            machines: vec![HerdrEntry::new("this machine", "demo")],
            ..Default::default()
        };
        let n = parse_mod_source_with(
            "import { terminals, machines, source, live } from \"herdr\";\n\
             import { v_flex, text, table, list, button } from \"ratatui-shell\";\n\
             export default v_flex([\n\
               text(live() ? 'live' : source()),\n\
               table([['terminal','detail'], ...terminals().map(t => [t.label, t.detail])]),\n\
               list(machines().map(m => m.label)),\n\
               button('Refresh', 'refresh'),\n\
             ]);",
            &data,
        )
        .unwrap();
        assert_eq!(n.children[0].text.as_deref(), Some("demo data (test)"));
        assert_eq!(n.children[1].rows[1], vec!["t1 claude", "working (demo)"]);
        assert_eq!(n.children[2].items, vec!["this machine"]);
        assert_eq!(n.children[3].on_click.as_deref(), Some("refresh"));

        // Default exports of both virtual modules work too.
        let n = parse_mod_source_with(
            "import herdr from \"herdr\";\n\
             import shell from \"ratatui-shell\";\n\
             export default shell.text(herdr.terminals()[0].label);",
            &data,
        )
        .unwrap();
        assert_eq!(n.text.as_deref(), Some("t1 claude"));
    }

    #[cfg(feature = "quickjs")]
    #[test]
    fn imports_gpui_aliases() {
        for alias in ["gpui-kit", "gpui-base"] {
            let n = parse_mod_source(&format!(
                "import {{ v_flex, text }} from \"{alias}\";\n\
                 export default v_flex([text('via {alias}')]);"
            ))
            .unwrap();
            assert_eq!(n.children[0].text.as_deref(), Some(format!("via {alias}").as_str()));
        }
    }

    #[cfg(feature = "quickjs")]
    #[test]
    fn relative_imports_and_watcher_tracks_helpers() {
        let dir = temp_dir("imports");
        let sub = dir.join("sub");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(
            dir.join("shared.js"),
            "export const label = 'shared v1';\n\
             import { terminals } from \"herdr\";\n\
             export const first = () => terminals()[0]?.label ?? 'none';\n",
        )
        .unwrap();
        std::fs::write(
            sub.join("helper.js"),
            "import { text } from \"ratatui-shell\";\n\
             export const greeting = (s) => text('hello ' + s);\n",
        )
        .unwrap();
        let p = sub.join("mod.js");
        std::fs::write(
            &p,
            "import { v_flex } from \"ratatui-shell\";\n\
             import { greeting } from \"./helper.js\";\n\
             import { label, first } from \"../shared.js\";\n\
             export default v_flex([greeting(label), greeting(first())]);",
        )
        .unwrap();
        let data = HerdrData {
            terminals: vec![crate::HerdrEntry::new("t7", "working")],
            ..Default::default()
        };
        let mut w = ModWatcher::new_with(p.clone(), data).unwrap();
        assert_eq!(w.node.children[0].text.as_deref(), Some("hello shared v1"));
        // Helpers can import "herdr" themselves.
        assert_eq!(w.node.children[1].text.as_deref(), Some("hello t7"));
        // Mod + both helpers are watched.
        assert_eq!(w.watched_files().len(), 3);
        assert!(!w.poll());

        // Editing only the helper hot-reloads the mod.
        std::thread::sleep(std::time::Duration::from_millis(1100));
        std::fs::write(
            dir.join("shared.js"),
            "export const label = 'shared v2';\n\
             import { terminals } from \"herdr\";\n\
             export const first = () => terminals()[0]?.label ?? 'none';\n",
        )
        .unwrap();
        assert!(w.poll(), "helper edit should reload: {:?}", w.last_error);
        assert_eq!(w.node.children[0].text.as_deref(), Some("hello shared v2"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[cfg(feature = "quickjs")]
    #[test]
    fn import_errors_are_clear() {
        // Unknown bare module.
        let e = parse_mod_source(
            "import { x } from \"nope\"; export default text('hi');",
        )
        .unwrap_err();
        assert!(e.contains("nope"), "error should name module: {e}");

        // Missing relative file.
        let dir = temp_dir("missing");
        let p = dir.join("mod.js");
        std::fs::write(
            &p,
            "import { x } from \"./missing.js\"; export default text('hi');",
        )
        .unwrap();
        let e = load_mod(&p).unwrap_err();
        assert!(e.contains("missing.js"), "error should name file: {e}");

        // Syntax error in an import-using mod is not masked by the
        // JSON-tree fallback.
        let e = parse_mod_source(
            "import { text } from \"ratatui-shell\"; export default text(;",
        )
        .unwrap_err();
        assert!(e.contains("JS error"), "syntax error expected: {e}");

        // Importing a name the virtual module does not export.
        let e = parse_mod_source(
            "import { agents } from \"herdr\"; export default text('hi');",
        )
        .unwrap_err();
        assert!(e.contains("agents"), "error should name export: {e}");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[cfg(feature = "quickjs")]
    #[test]
    fn watcher_keeps_last_good_on_import_error() {
        let dir = temp_dir("lastgood");
        std::fs::write(dir.join("helper.js"), "export const label = 'ok';").unwrap();
        let p = dir.join("mod.js");
        std::fs::write(
            &p,
            "import { text } from \"ratatui-shell\";\n\
             import { label } from \"./helper.js\";\n\
             export default text(label);",
        )
        .unwrap();
        let mut w = ModWatcher::new(p).unwrap();
        assert_eq!(w.node.text.as_deref(), Some("ok"));
        std::thread::sleep(std::time::Duration::from_millis(1100));
        std::fs::write(dir.join("helper.js"), "export const label = ;").unwrap();
        assert!(!w.poll());
        assert_eq!(w.node.text.as_deref(), Some("ok"), "last good tree kept");
        assert!(w.last_error.is_some());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[cfg(feature = "quickjs")]
    #[test]
    fn watcher_set_data_reevaluates_mod() {
        use crate::HerdrEntry;
        let dir = temp_dir("data");
        let p = dir.join("mod.js");
        // Import style: set_data must not serve stale module state.
        std::fs::write(
            &p,
            "import { terminals } from \"herdr\";\n\
             import { list } from \"ratatui-shell\";\n\
             export default list(terminals().map(t => t.label));",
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
        // And back to empty: no caching of the previous snapshot.
        assert!(w.set_data(HerdrData::default()));
        assert!(w.node.items.is_empty());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[cfg(feature = "quickjs")]
    #[test]
    fn pty_pane_builder_embeds_host_output() {
        let mut entry = crate::HerdrEntry::new("t1 claude", "working (demo)");
        entry.address = "t1".into();
        entry.output = vec!["$ echo hi".into(), "hi".into()];
        let data = HerdrData {
            terminals: vec![entry],
            selected: Some("t1".into()),
            focused: true,
            ..Default::default()
        };
        // Import style, no argument: selected terminal, focused.
        let n = parse_mod_source_with(
            "import { pty_pane } from \"ratatui-shell\";\n\
             import { selected, focused } from \"herdr\";\n\
             export default pty_pane({weight: 3});",
            &data,
        )
        .unwrap();
        assert_eq!(n.kind, "pty_pane");
        assert_eq!(n.terminal.as_deref(), Some("t1"));
        assert_eq!(n.lines, vec!["$ echo hi", "hi"]);
        assert!(n.focused);
        assert_eq!(n.weight, 3);
        // gpui alias + explicit terminal + scroll, global style.
        let n = parse_mod_source_with(
            "import { pty_pane } from \"gpui-kit\";\n\
             export default pty_pane(\"t1\", {scroll: 1});",
            &data,
        )
        .unwrap();
        assert_eq!(n.scroll, 1);
        assert_eq!(n.lines.len(), 2);
        // Unknown terminal: empty pane, no crash.
        let n = parse_mod_source_with(
            "export default pty_pane(\"t99\");",
            &data,
        )
        .unwrap();
        assert_eq!(n.terminal.as_deref(), Some("t99"));
        assert!(n.lines.is_empty());
        assert!(!n.focused);
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_mod_source("no object here").is_err());
        assert!(parse_mod_source("{not json}").is_err());
    }

    #[cfg(not(feature = "quickjs"))]
    #[test]
    fn imports_report_missing_quickjs() {
        let e = parse_mod_source(
            "import { text } from \"ratatui-shell\"; export default text('hi');",
        )
        .unwrap_err();
        assert!(e.contains("quickjs"), "{e}");
    }

    #[test]
    fn watcher_reloads_on_change_and_keeps_last_good() {
        let dir = temp_dir("watch");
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
