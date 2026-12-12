//! ratatui-shell: a declarative UI tree for JS mods, rendered to
//! Ratatui character cells instead of GPU pixels.
//!
//! The node vocabulary deliberately mirrors the gpui-shell / gpui-kit
//! builder names herdr-app mods already use (`v_flex`, `h_flex`, `div`,
//! `text`, `button`, `list`, `table`), plus `pty_pane` for a
//! terminal-output pane. The gpui-shell compatibility layer in
//! `loader` runs herdr-app-style fluent mods (`View` subclass,
//! `.child()` chains, pixel styles) in cells: pixel-ish values
//! (`padding`, `gap`) map to terminal cells here.
//!
//! Mod format (see `loader`): a `mod.js` ES module default-exporting
//! a tree — or a render function for async/stateful mods, with
//! host-driven `setTimeout`/`setInterval` timers — evaluated by
//! QuickJS (rquickjs, default feature). Mods
//! can `import { terminals } from "herdr"` and
//! `import { v_flex, text } from "ratatui-shell"` (aliases
//! `"gpui-kit"` / `"gpui-base"`), import relative `./helper.js`
//! files, or use the older builder globals + `herdr` global; a
//! plain JSON tree also works and is the fallback for
//! `--no-default-features` builds. Buttons record click hitboxes
//! during render (see `render::Hitbox`).

pub mod changelog;
pub mod workspace;
pub mod loader;
pub mod render;

pub use changelog::{ChangelogEntry, ChangelogSection};

use serde::{Deserialize, Serialize};

/// One node in a mod's UI tree.
///
/// Serialised form (what mods write):
/// ```json
/// { "type": "v_flex", "gap": 1, "children": [
///     { "type": "text", "text": "hello" },
///     { "type": "button", "text": "Refresh", "on_click": "refresh" }
/// ] }
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiNode {
    /// v_flex | h_flex | div | text | paragraph | button | list |
    /// table | pty_pane
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<UiNode>,
    /// Rows for `list` (one string per row).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<String>,
    /// Rows for `table` (one Vec of cells per row; first row is header).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rows: Vec<Vec<String>>,
    /// Cells of spacing between flex children.
    #[serde(default)]
    pub gap: u16,
    /// Cells of padding inside a `div`.
    #[serde(default)]
    pub padding: u16,
    /// Relative flex weight (default 1).
    #[serde(default = "one")]
    pub weight: u16,
    /// Click handler name, dispatched by the host on mouse click
    /// (see `render::Hitbox` / `render::action_at`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_click: Option<String>,
    /// Terminal address/name a `pty_pane` shows (e.g. "t1").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terminal: Option<String>,
    /// Output lines a `pty_pane` shows, oldest first. The host
    /// supplies these via `HerdrData` (see `HerdrEntry::output`);
    /// the JS `pty_pane` builder copies them into the node.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<String>,
    /// Lines a `pty_pane` is scrolled up from the bottom (0 = tail).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub scroll: u16,
    /// A `pty_pane` the host has keyboard focus on (title marker).
    #[serde(default, skip_serializing_if = "is_false")]
    pub focused: bool,
    /// Foreground color, `#rrggbb` (gpui `text_color` compat).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fg: Option<String>,
    /// Background color, `#rrggbb` (gpui `bg` compat).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bg: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub bold: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub dim: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub italic: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub underline: bool,
}

/// Resource caps for mod-supplied UI trees (#82). Generous vs
/// shipped mods (tens of nodes) and terminal size, far below
/// host OOM / stack-overflow territory.
pub const MAX_TREE_NODES: usize = 10_000;
pub const MAX_TREE_DEPTH: usize = 64;
pub const MAX_TREE_STRING: usize = 64 * 1024;
pub const MAX_TREE_STRING_TOTAL: usize = 2 * 1024 * 1024;
pub const MAX_TREE_ROWS: usize = 2_000;
pub const MAX_TREE_COLS: usize = 64;

/// Iterative drop (#82): the derived recursive drop of a deeply
/// nested tree (however constructed) would overflow the host
/// stack. Drain descendants into a worklist, leaving each node
/// childless before it drops.
impl Drop for UiNode {
    fn drop(&mut self) {
        let mut stack: Vec<UiNode> = std::mem::take(&mut self.children);
        while let Some(mut node) = stack.pop() {
            stack.append(&mut node.children);
            // `node` now has no children: its own drop is shallow.
        }
    }
}

fn is_zero(n: &u16) -> bool { *n == 0 }
fn is_false(b: &bool) -> bool { !*b }

/// One terminal/machine row handed to mods via the `herdr` global.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct HerdrEntry {
    pub label: String,
    pub detail: String,
    /// Address used with hc RPCs ("t7", a name, or "machine/t7").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub address: String,
    /// Recent terminal output lines (oldest first), for `pty_pane`.
    /// Empty until the host has read this terminal.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub output: Vec<String>,
    /// Terminal working directory, when the hc record carries
    /// one (`cwd`); None when unverified/absent — the host then
    /// labels file/git bindings as process cwd instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
}

impl HerdrEntry {
    pub fn new(label: impl Into<String>, detail: impl Into<String>) -> Self {
        HerdrEntry {
            label: label.into(),
            detail: detail.into(),
            address: String::new(),
            output: Vec::new(),
            cwd: None,
        }
    }
}

/// Snapshot of herdr-core state handed to mods on load/reload/refresh.
///
/// In JS this is exposed as:
/// `herdr.terminals()` / `herdr.machines()` ->
/// `[{label, detail, address, output}, ...]`,
/// `herdr.source()` -> string, `herdr.live()` -> bool,
/// `herdr.selected()` -> selected terminal address or null,
/// `herdr.focused()` -> bool (pane keyboard focus).
/// `live` is false for clearly-labelled demo data.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct HerdrData {
    pub source: String,
    pub live: bool,
    #[serde(default)]
    pub terminals: Vec<HerdrEntry>,
    #[serde(default)]
    pub machines: Vec<HerdrEntry>,
    /// Address of the sidebar-selected terminal, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selected: Option<String>,
    /// Whether the selected terminal's pane has keyboard focus.
    #[serde(default, skip_serializing_if = "is_false")]
    pub focused: bool,
    /// Working directory for file/git bindings: the selected
    /// terminal's cwd when its record carries one, else the
    /// process cwd. None in demo (bindings use a fixture).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workdir: Option<String>,
    /// Honest label for `workdir`'s origin, shown in UI/check.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub workdir_source: String,
    /// Host-computed bug-report markdown (`herdr.reportIssue()`),
    /// empty when the host did not supply one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub report_markdown: String,
    /// Prefilled new-issue URL for `report_markdown`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub report_url: String,
    /// Extra read-only roots for file bindings (config homes).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub config_roots: Vec<String>,
}

fn one() -> u16 {
    1
}

impl UiNode {
    fn leaf(kind: &str, text: impl Into<String>) -> Self {
        UiNode {
            kind: kind.into(),
            text: Some(text.into()),
            title: None,
            children: Vec::new(),
            items: Vec::new(),
            rows: Vec::new(),
            gap: 0,
            padding: 0,
            weight: 1,
            on_click: None,
            terminal: None,
            lines: Vec::new(),
            scroll: 0,
            focused: false,
            fg: None,
            bg: None,
            bold: false,
            dim: false,
            italic: false,
            underline: false,
        }
    }
    fn container(kind: &str, children: Vec<UiNode>) -> Self {
        UiNode {
            kind: kind.into(),
            text: None,
            title: None,
            children,
            items: Vec::new(),
            rows: Vec::new(),
            gap: 0,
            padding: 0,
            weight: 1,
            on_click: None,
            terminal: None,
            lines: Vec::new(),
            scroll: 0,
            focused: false,
            fg: None,
            bg: None,
            bold: false,
            dim: false,
            italic: false,
            underline: false,
        }
    }
    pub fn title(mut self, t: impl Into<String>) -> Self {
        self.title = Some(t.into());
        self
    }
    pub fn gap(mut self, g: u16) -> Self {
        self.gap = g;
        self
    }
    pub fn padding(mut self, p: u16) -> Self {
        self.padding = p;
        self
    }
    pub fn weight(mut self, w: u16) -> Self {
        self.weight = w.max(1);
        self
    }
    pub fn on_click(mut self, name: impl Into<String>) -> Self {
        self.on_click = Some(name.into());
        self
    }
    /// Total node count, for --check output and tests.
    /// Iterative: a hostile/deep tree must not overflow the
    /// host stack just by being counted (#82).
    pub fn count(&self) -> usize {
        let mut n = 0usize;
        let mut stack = vec![self];
        while let Some(node) = stack.pop() {
            n += 1;
            stack.extend(node.children.iter());
        }
        n
    }

    /// Validate a mod-supplied tree against resource caps
    /// (#82), iteratively. Called at tree entry (JS extract and
    /// JSON-tree parse) before the tree is cloned/rendered, so
    /// count/depth/string bombs are rejected with an error
    /// instead of OOMing or stack-overflowing the host.
    pub fn validate(&self) -> Result<(), String> {
        let mut nodes = 0usize;
        let mut strings = 0usize;
        let mut stack: Vec<(&UiNode, usize)> = vec![(self, 1)];
        while let Some((node, depth)) = stack.pop() {
            if depth > MAX_TREE_DEPTH {
                return Err(format!(
                    "mod: UI tree deeper than {MAX_TREE_DEPTH} levels (rejected, #82)"
                ));
            }
            nodes += 1;
            if nodes > MAX_TREE_NODES {
                return Err(format!(
                    "mod: UI tree over {MAX_TREE_NODES} nodes (rejected, #82)"
                ));
            }
            let mut check = |s: &str| -> Result<(), String> {
                if s.len() > MAX_TREE_STRING {
                    return Err(format!(
                        "mod: UI string over {MAX_TREE_STRING} bytes (rejected, #82)"
                    ));
                }
                strings += s.len();
                if strings > MAX_TREE_STRING_TOTAL {
                    return Err(format!(
                        "mod: UI strings over {MAX_TREE_STRING_TOTAL} bytes total (rejected, #82)"
                    ));
                }
                Ok(())
            };
            check(&node.kind)?;
            for s in [&node.text, &node.title, &node.on_click, &node.terminal, &node.fg, &node.bg]
                .into_iter()
                .flatten()
            {
                check(s)?;
            }
            for s in node.items.iter().chain(node.lines.iter()) {
                check(s)?;
            }
            if node.items.len() > MAX_TREE_ROWS || node.lines.len() > MAX_TREE_ROWS {
                return Err(format!(
                    "mod: UI list/lines over {MAX_TREE_ROWS} rows (rejected, #82)"
                ));
            }
            if node.rows.len() > MAX_TREE_ROWS {
                return Err(format!(
                    "mod: UI table over {MAX_TREE_ROWS} rows (rejected, #82)"
                ));
            }
            for row in &node.rows {
                if row.len() > MAX_TREE_COLS {
                    return Err(format!(
                        "mod: UI table over {MAX_TREE_COLS} columns (rejected, #82)"
                    ));
                }
                for s in row {
                    check(s)?;
                }
            }
            for child in &node.children {
                stack.push((child, depth + 1));
            }
        }
        Ok(())
    }
}

// Builder functions, named after the gpui-shell vocabulary.
pub fn v_flex(children: Vec<UiNode>) -> UiNode {
    UiNode::container("v_flex", children)
}
pub fn h_flex(children: Vec<UiNode>) -> UiNode {
    UiNode::container("h_flex", children)
}
pub fn div(children: Vec<UiNode>) -> UiNode {
    UiNode::container("div", children)
}
pub fn text(s: impl Into<String>) -> UiNode {
    UiNode::leaf("text", s)
}
pub fn paragraph(s: impl Into<String>) -> UiNode {
    UiNode::leaf("paragraph", s)
}
pub fn button(label: impl Into<String>) -> UiNode {
    UiNode::leaf("button", label)
}
pub fn list(items: Vec<String>) -> UiNode {
    let mut n = UiNode::container("list", Vec::new());
    n.items = items;
    n
}
/// A bordered pane showing one terminal's output lines.
/// `scroll` is lines up from the bottom (0 = follow the tail).
pub fn pty_pane(terminal: impl Into<String>, lines: Vec<String>) -> UiNode {
    let mut n = UiNode::leaf("pty_pane", "");
    n.text = None;
    n.terminal = Some(terminal.into());
    n.lines = lines;
    n
}
pub fn table(rows: Vec<Vec<String>>) -> UiNode {
    let mut n = UiNode::container("table", Vec::new());
    n.rows = rows;
    n
}

pub use loader::{
    load_mod, load_mod_with, parse_mod_source, parse_mod_source_with, ModKind,
    ModWatcher,
};
/// Hitbox action for a mod `pty_pane` click (#68).
pub const PTY_PANE_ACTION: &str = "__pty_pane_focus";
pub use render::{
    action_at, merge_border_junctions, render, render_styled, render_styled_in_frame,
    render_with_hitboxes, BorderStyle, Hitbox, PaneStyle,
};

/// A side effect a mod asked the host to perform
/// (`herdr.copyText()` / `herdr.openUrl()`). Mods only queue
/// effects; the host validates and executes them after a click /
/// hotkey dispatch, so `--snapshot` never copies or opens
/// anything.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostEffect {
    CopyText(String),
    OpenUrl(String),
}

/// Validate a mod-requested URL: https only, a real host, no
/// whitespace/control characters (no shell/escape smuggling).
pub fn validate_open_url(url: &str) -> Result<(), String> {
    let rest = url.strip_prefix("https://")
        .ok_or_else(|| "openUrl: only https:// URLs are allowed".to_string())?;
    if url.len() > 8192 || url.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("openUrl: URL too long or contains whitespace/control".into());
    }
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.rsplit('@').next().unwrap_or("");
    if host.is_empty() || !host.contains('.') && host != "localhost" {
        return Err("openUrl: URL has no valid host".into());
    }
    Ok(())
}
