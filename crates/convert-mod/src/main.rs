//! convert-mod: convert a herdr-app mod (gpui-kit / gpui-base
//! fluent style) into a ratatui-shell mod for herdr-rtui, with
//! a report listing what is Supported / Converted /
//! Approximated / Not supported — each with line numbers and a
//! suggested replacement where one exists. Nothing is silently
//! dropped: unsupported chain links are removed or commented
//! out with a `TODO(convert-mod)` marker, and every finding is
//! in the report.
//!
//! This is a line-based scanner, not a full JS parser: it
//! classifies imports, fluent method calls, and known herdr /
//! cx API calls. The runtime compat layer (ratatui-shell)
//! already runs most herdr-app-style mods as-is; this tool is
//! for auditing a mod before porting it, and for rewriting
//! gpui imports to `ratatui-shell`.
//!
//! Usage:
//!   convert-mod <input.js> [-o <output.js>] [--report <file>]
//!               [--json]
//! Without `-o`, converted source goes to stdout and the report
//! to stderr. With `-o`, the report goes to stdout (or
//! `--report`). Exit code: 0 = nothing unsupported,
//! 2 = unsupported findings present, 1 = usage / IO error.

use std::collections::BTreeMap;
use std::process::ExitCode;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Category {
    Supported,
    Converted,
    Approximated,
    NotSupported,
}

impl Category {
    fn title(self) -> &'static str {
        match self {
            Category::Supported => "Supported",
            Category::Converted => "Converted",
            Category::Approximated => "Approximated",
            Category::NotSupported => "Not supported",
        }
    }
    fn key(self) -> &'static str {
        match self {
            Category::Supported => "supported",
            Category::Converted => "converted",
            Category::Approximated => "approximated",
            Category::NotSupported => "not_supported",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Finding {
    category: Category,
    item: String,
    lines: Vec<usize>,
    note: String,
}

struct Report {
    findings: Vec<Finding>,
}

impl Report {
    fn add(&mut self, category: Category, item: &str, line: usize, note: &str) {
        if let Some(f) = self
            .findings
            .iter_mut()
            .find(|f| f.category == category && f.item == item)
        {
            if !f.lines.contains(&line) {
                f.lines.push(line);
            }
            return;
        }
        self.findings.push(Finding {
            category,
            item: item.to_string(),
            lines: vec![line],
            note: note.to_string(),
        });
    }
    fn count(&self, category: Category) -> usize {
        self.findings.iter().filter(|f| f.category == category).count()
    }
    fn render_text(&self, input_name: &str) -> String {
        let mut out = format!("convert-mod report for {input_name}\n");
        for cat in [
            Category::Supported,
            Category::Converted,
            Category::Approximated,
            Category::NotSupported,
        ] {
            let items: Vec<&Finding> =
                self.findings.iter().filter(|f| f.category == cat).collect();
            out.push_str(&format!("\n{} ({})\n", cat.title(), items.len()));
            if items.is_empty() {
                out.push_str("  (none)\n");
            }
            for f in items {
                let lines: Vec<String> =
                    f.lines.iter().take(8).map(|l| l.to_string()).collect();
                let more = if f.lines.len() > 8 {
                    format!(" +{} more", f.lines.len() - 8)
                } else {
                    String::new()
                };
                out.push_str(&format!(
                    "  line {}{}: {} — {}\n",
                    lines.join(", "),
                    more,
                    f.item,
                    f.note
                ));
            }
        }
        out.push_str(&format!(
            "\nsummary: {} supported, {} converted, {} approximated, {} not supported\n",
            self.count(Category::Supported),
            self.count(Category::Converted),
            self.count(Category::Approximated),
            self.count(Category::NotSupported),
        ));
        out
    }
    fn render_json(&self, input_name: &str) -> String {
        fn esc(s: &str) -> String {
            s.replace('\\', "\\\\")
                .replace('"', "\\\"")
                .replace('\n', "\\n")
        }
        let mut by_cat: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        for f in &self.findings {
            let lines: Vec<String> = f.lines.iter().map(|l| l.to_string()).collect();
            by_cat.entry(f.category.key()).or_default().push(format!(
                "{{\"item\":\"{}\",\"lines\":[{}],\"note\":\"{}\"}}",
                esc(&f.item),
                lines.join(","),
                esc(&f.note)
            ));
        }
        let mut parts = Vec::new();
        for cat in [
            Category::Supported,
            Category::Converted,
            Category::Approximated,
            Category::NotSupported,
        ] {
            let items = by_cat.get(cat.key()).cloned().unwrap_or_default();
            parts.push(format!("\"{}\":[{}]", cat.key(), items.join(",")));
        }
        format!(
            "{{\"input\":\"{}\",{}}}",
            esc(input_name),
            parts.join(",")
        )
    }
}

/// Fluent methods that work as-is in cells.
const SUPPORTED_METHODS: &[&str] = &[
    "child", "children", "when", "content", "header", "footer",
    "panel", "trigger", "fallback", "on_click", "id",
];
/// Style methods approximated as cells / weights / colors.
const APPROX_METHODS: &[(&str, &str)] = &[
    ("gap", "pixels -> cells (~8px/cell)"),
    ("p", "pixels -> cell padding"),
    ("px", "pixels -> cell padding"),
    ("py", "pixels -> at most 1 cell row"),
    ("pt", "pixels -> at most 1 cell row"),
    ("pb", "pixels -> at most 1 cell row"),
    ("pl", "pixels -> cell padding"),
    ("pr", "pixels -> cell padding"),
    ("m", "margin ignored in cell layout"),
    ("mt", "margin ignored in cell layout"),
    ("mb", "margin ignored in cell layout"),
    ("ml", "margin ignored in cell layout"),
    ("mr", "margin ignored in cell layout"),
    ("flex", "flex container; direction from v_flex/h_flex"),
    ("border_t", "cell border box"),
    ("border_b", "cell border box"),
    ("border_l", "cell border box"),
    ("border_r", "cell border box"),
    ("overflow_y_scrollbar", "cells clip; no scrollbar"),
    ("overflow_x_scrollbar", "cells clip; no scrollbar"),
    ("overflow_scroll", "cells clip"),
    ("spin", "no animation in cells; static"),
    ("mx", "margin ignored in cell layout"),
    ("my", "margin ignored in cell layout"),
    ("flex_1", "flex weight 3"),
    ("flex_grow", "flex weight"),
    ("flex_none", "weight 1 (no fixed size)"),
    ("flex_auto", "weight 1"),
    ("flex_shrink", "ignored; cells clip"),
    ("flex_col", "div becomes v_flex"),
    ("flex_row", "div becomes h_flex"),
    ("w", "width -> flex weight"),
    ("h", "height -> flex weight"),
    ("size", "size -> flex weight"),
    ("w_full", "weight 5"),
    ("h_full", "weight 5"),
    ("size_full", "weight 5"),
    ("min_w", "ignored"),
    ("min_h", "ignored"),
    ("max_w", "ignored"),
    ("max_h", "ignored"),
    ("bg", "hex background color on cells"),
    ("text_color", "hex foreground color on cells"),
    ("border_color", "foreground color"),
    ("border", "cell border box"),
    ("font_bold", "bold cells"),
    ("font_semibold", "bold cells"),
    ("font_extrabold", "bold cells"),
    ("font_black", "bold cells"),
    ("font_light", "dim cells"),
    ("font_thin", "dim cells"),
    ("font_medium", "normal weight"),
    ("font_family", "ignored; terminal font"),
    ("font_weight", ">=600 bold"),
    ("italic", "italic cells"),
    ("underline", "underlined cells"),
    ("text_size", ">=16 bold, <=11 dim"),
    ("truncate", "cells clip"),
    ("overflow_hidden", "cells clip"),
    ("items_center", "alignment ignored"),
    ("items_start", "alignment ignored"),
    ("items_end", "alignment ignored"),
    ("justify_center", "alignment ignored"),
    ("justify_start", "alignment ignored"),
    ("justify_end", "alignment ignored"),
    ("justify_between", "alignment ignored"),
    ("selected", "bold when selected"),
    ("checked", "bold when checked"),
    ("disabled", "dim when disabled"),
    ("accessibility_label", "ignored; no a11y tree in cells"),
    ("role", "ignored; no a11y tree in cells"),
];
/// Methods with no cell equivalent. Removed/commented in output.
const UNSUPPORTED_METHODS: &[(&str, &str)] = &[
    ("hover", "no hover state in cells; style the resting state"),
    ("active", "no active state in cells"),
    ("on_mouse_down", "only on_click is dispatched; use on_click"),
    ("on_mouse_up", "only on_click is dispatched; use on_click"),
    ("on_mouse_down_out", "only on_click is dispatched"),
    ("on_mouse_move", "no mouse-move events in cells"),
    ("on_key_down", "host owns keys (j/k/Enter/Esc/q/r)"),
    ("on_key_up", "host owns keys"),
    ("on_scroll_wheel", "no scroll events; use pty_pane scroll"),
    ("on_hover", "no hover events in cells"),
    ("tooltip", "no tooltips in cells; put text inline"),
    ("cursor_pointer", "terminal cursor is not styled"),
    ("rounded", "square cells; no corner radius"),
    ("shadow", "no shadows in cells"),
    ("shadow_sm", "no shadows in cells"),
    ("shadow_md", "no shadows in cells"),
    ("shadow_lg", "no shadows in cells"),
    ("absolute", "no absolute positioning; use flex layout"),
    ("relative", "no relative positioning; use flex layout"),
    ("inset_0", "no absolute positioning; use flex layout"),
    ("opacity", "no opacity in cells; use dim"),
    ("track_focus", "host owns focus"),
    ("tab_index", "host owns focus order"),
];
/// herdr module functions: (name, category, note).
const HERDR_APIS: &[(&str, Category, &str)] = &[
    ("terminals", Category::Supported, "label/detail/address/output + name/title/status aliases"),
    ("machines", Category::Approximated, "label/detail plus name/layout fields"),
    ("agents", Category::Approximated, "derived from terminals; pane/space/tab synthesized"),
    ("spaces", Category::Approximated, "one synthetic space; terminals as tabs"),
    ("panes", Category::Approximated, "derived from terminals; cwd/branch null"),
    ("props", Category::Approximated, "always {} in rtui"),
    ("theme", Category::Approximated, "fixed rtui palette, same token names"),
    ("platform", Category::Supported, "returns \"rtui\"; branch on it"),
    ("focused", Category::Approximated, "bool in rtui, object|null in herdr-app"),
    ("selected", Category::Supported, "selected terminal address"),
    ("source", Category::Supported, "snapshot source label"),
    ("live", Category::Supported, "live vs demo data"),
    ("changelog", Category::Supported, "embedded changelog entries, newest first"),
    ("action", Category::Supported, "named mod action for buttons/hotkeys"),
    ("hotkey", Category::Supported, "register a mod hotkey"),
    ("shared", Category::Approximated, "in-memory, not persisted"),
    ("setShared", Category::Approximated, "in-memory, re-renders this mod"),
    ("checking", Category::Supported, "always false"),
    ("run", Category::NotSupported, "app commands do not exist in rtui; use on_click actions refresh/quit"),
    ("exec", Category::NotSupported, "mods cannot run programs in rtui"),
    ("hc", Category::NotSupported, "use terminals()/agents() snapshot data"),
    ("readTextFile", Category::Approximated, "guarded read under workdir/config roots, 64 KiB cap, promise of text"),
    ("workdir", Category::Supported, "selected terminal cwd (or labelled process cwd; demo fixture)"),
    ("files", Category::Supported, "list workdir entries {name,path,is_dir,size}, read-only, capped"),
    ("readFile", Category::Supported, "guarded text read {path,text,size,truncated}, 64 KiB cap"),
    ("gitStatus", Category::Supported, "branch + porcelain entries for the workdir"),
    ("gitDiff", Category::Supported, "unstaged diff lines {kind,text}, capped"),
    ("writeTextFile", Category::NotSupported, "no file access from rtui mods"),
    ("knownAgents", Category::NotSupported, "use agents()"),
    ("pickFolder", Category::NotSupported, "no file picker in a terminal client"),
    ("pickFiles", Category::NotSupported, "no file picker in a terminal client"),
    ("openOverlay", Category::NotSupported, "no overlays; render inline"),
    ("closeOverlay", Category::Approximated, "no-op"),
    ("notify", Category::NotSupported, "no toasts; render status inline"),
    ("playSound", Category::Approximated, "no-op"),
    ("nextCommand", Category::NotSupported, "host owns keys"),
    ("watchFolder", Category::NotSupported, "use setInterval polling of snapshot data"),
    ("terminalRows", Category::NotSupported, "use pty_pane / terminal output lines"),
    ("setWindowTitle", Category::Approximated, "no-op"),
    ("setBadge", Category::Approximated, "no-op"),
    ("setAgentOrder", Category::Approximated, "no-op; sidebar order is host-owned"),
    ("window", Category::Approximated, "always null"),
    ("layouts", Category::Approximated, "always []"),
    ("layout", Category::Approximated, "always null"),
    ("commands", Category::Approximated, "always []"),
    ("keys", Category::Approximated, "always []"),
    ("fonts", Category::Approximated, "always []"),
    ("settings", Category::Approximated, "always {}"),
    ("home", Category::Approximated, "always empty string"),
    ("appHome", Category::Approximated, "always empty string"),
];
/// JS builtins / common methods never classified.
const BUILTIN_METHODS: &[&str] = &[
    "map", "filter", "forEach", "find", "findIndex", "some", "every",
    "reduce", "slice", "splice", "join", "split", "trim", "replace",
    "replaceAll", "includes", "indexOf", "startsWith", "endsWith",
    "toString", "toLowerCase", "toUpperCase", "push", "pop", "shift",
    "unshift", "sort", "reverse", "keys", "values", "entries", "then",
    "catch", "finally", "test", "exec", "match", "padStart", "padEnd",
    "repeat", "charAt", "substring", "concat", "flat", "flatMap",
    "fill", "at", "log", "warn", "error", "stringify", "parse",
    "now", "random", "floor", "ceil", "round", "min", "max", "abs",
    "get", "set", "has", "delete", "add", "clear", "notify", "spawn",
    "sleep", "timer", "after", "every", "render", "init", "update",
    "close", "focus", "release", "set_props", "cancel", "is_done",
    "stop_propagation", "focus_handle", "isArray", "on", "value",
    "set_value", "set_selected_range", "blur", "getItem", "setItem",
    "removeItem", "scroll_to_item", "scroll_to", "offset",
    "viewport_size", "vertical", "horizontal", "move_to", "line_to",
    "build", "add_polygon", "linear_gradient", "checkerboard",
    "paint_path", "fill", "stroke",
];

fn is_ident_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_' || c == '$'
}
fn is_ident(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '$'
}

/// Blank out string/comment contents for detection, preserving
/// byte length and line structure (indices into the scrubbed
/// line are used to edit the original, so a multi-byte char in
/// a string must blank to the same number of bytes).
fn scrub(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    let mut quote: Option<char> = None;
    while let Some(c) = chars.next() {
        match quote {
            Some(q) => {
                if c == '\\' {
                    out.push(' ');
                    if let Some(n) = chars.next() {
                        out.extend(std::iter::repeat_n(' ', n.len_utf8()));
                    }
                } else if c == q {
                    quote = None;
                    out.push(c);
                } else {
                    out.extend(std::iter::repeat_n(' ', c.len_utf8()));
                }
            }
            None => {
                if c == '"' || c == '\'' || c == '`' {
                    quote = Some(c);
                    out.push(c);
                } else if c == '/' && chars.peek() == Some(&'/') {
                    out.push_str("//");
                    for c in chars.by_ref() {
                        out.extend(std::iter::repeat_n(' ', c.len_utf8()));
                    }
                    break;
                } else {
                    out.push(c);
                }
            }
        }
    }
    out
}

/// Method calls `.name(` in a scrubbed line: (name, byte index of '.').
fn method_calls(line: &str) -> Vec<(String, usize)> {
    // Char vector for scanning, but returned indices are byte
    // indices (removals use replace_range on the original line;
    // unicode before a removal must not shift it).
    let byte_of: Vec<usize> = line.char_indices().map(|(i, _)| i)
        .chain([line.len()]).collect();
    let bytes: Vec<char> = line.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == '.' && i + 1 < bytes.len() && is_ident_start(bytes[i + 1]) {
            let start = i + 1;
            let mut j = start;
            while j < bytes.len() && is_ident(bytes[j]) {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == '(' {
                // receiver check: this.foo() is the mod's own method
                let before: String = bytes[..i].iter().collect();
                if !before.trim_end().ends_with("this") {
                    out.push((bytes[start..j].iter().collect(), byte_of[i]));
                }
            }
            i = j;
        } else {
            i += 1;
        }
    }
    out
}

/// Bare calls `name(` (not preceded by '.' or ident char).
fn bare_calls(line: &str) -> Vec<String> {
    let bytes: Vec<char> = line.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if is_ident_start(bytes[i])
            && (i == 0 || (!is_ident(bytes[i - 1]) && bytes[i - 1] != '.'))
        {
            let start = i;
            while i < bytes.len() && is_ident(bytes[i]) {
                i += 1;
            }
            if i < bytes.len() && bytes[i] == '(' {
                out.push(bytes[start..i].iter().collect());
            }
        } else {
            i += 1;
        }
    }
    out
}

/// Balanced-paren span starting at the '(' at byte `open` in the
/// original line; returns end byte index (exclusive) if it
/// closes on this line.
fn paren_span(line: &str, open: usize) -> Option<usize> {
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    for (i, c) in line.char_indices().skip_while(|(i, _)| *i < open) {
        match quote {
            Some(q) => {
                if c == q {
                    quote = None;
                }
            }
            None => match c {
                '"' | '\'' | '`' => quote = Some(c),
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(i + 1);
                    }
                }
                _ => {}
            },
        }
    }
    None
}

fn approx_note(method: &str) -> Option<&'static str> {
    if let Some((_, note)) = APPROX_METHODS.iter().find(|(n, _)| *n == method) {
        return Some(note);
    }
    // Tailwind-suffix forms: gap_2, p_4, px_6, w_full, text_lg...
    if let Some((base, suffix)) = method.rsplit_once('_') {
        if APPROX_METHODS.iter().any(|(n, _)| *n == base)
            && (suffix.chars().all(|c| c.is_ascii_digit())
                || ["full", "px", "xs", "sm", "base", "lg", "xl", "0p5", "1p5", "2p5"]
                    .contains(&suffix))
        {
            return Some("tailwind scale -> cells");
        }
    }
    None
}

fn unsupported_note(method: &str) -> Option<&'static str> {
    if let Some((_, note)) = UNSUPPORTED_METHODS.iter().find(|(n, _)| *n == method) {
        return Some(note);
    }
    for prefix in ["rounded", "shadow", "cursor_", "inset", "z_"] {
        if method.starts_with(prefix) {
            return Some("no cell equivalent; removed");
        }
    }
    None
}

pub(crate) struct Conversion {
    pub output: String,
    pub report: Report,
}

pub(crate) fn convert(src: &str, input_name: &str) -> Conversion {
    let mut report = Report { findings: Vec::new() };
    let mut out_lines: Vec<String> = Vec::new();
    let mut herdr_imports: Vec<String> = Vec::new();
    // Paren depth of a multi-line unsupported statement call
    // being commented out (gallery mods: openOverlay({ ... })
    // spanning lines; commenting only line 1 orphaned the rest).
    let mut removing_depth: i32 = 0;
    // Unsupported promise call whose .then/.catch chain continues
    // on following lines (found in external mods: exec(...)
    // newline .then(...) orphaned after `void 0;`).
    let mut removing_chain = false;

    for (idx, raw) in src.lines().enumerate() {
        let line_no = idx + 1;
        let scrubbed = scrub(raw);
        let mut line = raw.to_string();

        if removing_depth > 0 {
            removing_depth += scrubbed.matches('(').count() as i32
                - scrubbed.matches(')').count() as i32;
            if removing_depth <= 0
                && !scrubbed.trim_end().ends_with([';', ','])
            {
                removing_chain = true;
            }
            let indent = &raw[..raw.len() - raw.trim_start().len()];
            out_lines.push(format!("{indent}// TODO(convert-mod): {raw}"));
            continue;
        }
        if removing_chain {
            if scrubbed.trim_start().starts_with('.') {
                removing_depth = scrubbed.matches('(').count() as i32
                    - scrubbed.matches(')').count() as i32;
                if removing_depth <= 0
                    && scrubbed.trim_end().ends_with([';', ','])
                {
                    removing_chain = false;
                }
                let indent = &raw[..raw.len() - raw.trim_start().len()];
                out_lines.push(format!("{indent}// TODO(convert-mod): {raw}"));
                continue;
            }
            removing_chain = false;
        }

        // Imports.
        if scrubbed.trim_start().starts_with("import") {
            if let Some(mod_name) = extract_import_module(raw) {
                match mod_name.as_str() {
                    "gpui-kit" | "gpui-base" | "gpui" => {
                        report.add(
                            Category::Converted,
                            &format!("import from \"{mod_name}\""),
                            line_no,
                            "rewritten to \"ratatui-shell\" (runtime alias also works)",
                        );
                        line = line.replace(
                            &format!("\"{mod_name}\""),
                            "\"ratatui-shell\"",
                        )
                        .replace(&format!("'{mod_name}'"), "\"ratatui-shell\"");
                    }
                    "herdr" => {
                        report.add(
                            Category::Supported,
                            "import from \"herdr\"",
                            line_no,
                            "snapshot bindings; see per-function findings",
                        );
                        herdr_imports.extend(extract_import_names(raw));
                    }
                    "ratatui-shell" => {
                        report.add(
                            Category::Supported,
                            "import from \"ratatui-shell\"",
                            line_no,
                            "native builders",
                        );
                    }
                    m if m.starts_with("./") || m.starts_with("../") => {
                        report.add(
                            Category::Supported,
                            &format!("import from \"{m}\""),
                            line_no,
                            "relative imports hot-reload",
                        );
                    }
                    m if is_node_builtin(m) => {
                        let (cat, note) = node_builtin_note(m);
                        report.add(cat, &format!("import from \"{m}\""), line_no, note);
                    }
                    m => {
                        report.add(
                            Category::NotSupported,
                            &format!("import from \"{m}\""),
                            line_no,
                            "unknown module in rtui; available: herdr, ratatui-shell, gpui-kit, gpui-base, relative files",
                        );
                    }
                }
            }
        }

        // View class / render / cx.
        if scrubbed.contains("extends View") {
            report.add(
                Category::Supported,
                "class extends View",
                line_no,
                "instantiated once; init(props, cx) + render(cx)",
            );
        }
        for (item, note) in [
            ("cx.notify", "re-renders the mod"),
            ("cx.spawn", "runs on the host tick/promise pump"),
            ("cx.sleep", "host-driven timer"),
            ("cx.timer", "host-driven timers"),
        ] {
            if scrubbed.contains(&format!("{item}(")) || scrubbed.contains(&format!("{item}.")) {
                report.add(Category::Supported, item, line_no, note);
            }
        }
        if scrubbed.contains("cx.theme(") {
            report.add(
                Category::Approximated,
                "cx.theme",
                line_no,
                "fixed rtui palette",
            );
        }

        // Fluent method calls.
        let mut removals: Vec<(usize, usize, String)> = Vec::new();
        for (method, dot) in method_calls(&scrubbed) {
            if BUILTIN_METHODS.contains(&method.as_str())
                && !SUPPORTED_METHODS.contains(&method.as_str())
            {
                continue;
            }
            if SUPPORTED_METHODS.contains(&method.as_str()) {
                report.add(
                    Category::Supported,
                    &format!(".{method}()"),
                    line_no,
                    "fluent compat builder",
                );
            } else if let Some(note) = approx_note(&method) {
                report.add(
                    Category::Approximated,
                    &format!(".{method}()"),
                    line_no,
                    note,
                );
            } else if method == "new" {
                report.add(
                    Category::Approximated,
                    ".new()",
                    line_no,
                    "gpui-base component constructor -> button/div node",
                );
            } else if let Some(note) = unsupported_note(&method) {
                report.add(
                    Category::NotSupported,
                    &format!(".{method}()"),
                    line_no,
                    note,
                );
                // Remove the chain link if it closes on this line.
                let open = dot + 1 + method.len();
                if let Some(end) = paren_span(&line, open) {
                    removals.push((dot, end, method.clone()));
                }
            } else {
                report.add(
                    Category::NotSupported,
                    &format!(".{method}()"),
                    line_no,
                    "unknown method; runtime no-ops it — check it is not load-bearing",
                );
            }
        }
        // Apply removals right-to-left. A line that becomes only
        // a chain fragment is commented out instead.
        // Drop removals nested inside another removal (e.g.
        // .opacity() inside .hover((s) => s.opacity(0.88))):
        // removing the inner span first would shift the outer
        // span and corrupt the line.
        let all_removals = removals.clone();
        removals.retain(|(s, e, _)| {
            !all_removals.iter().any(|(os, oe, _)| {
                os <= s && e <= oe && (os, oe) != (s, e)
            })
        });
        removals.sort_by(|a, b| b.0.cmp(&a.0));
        // Apply all removals against original byte indices first;
        // appending TODO comments between removals would shift
        // indices and corrupt the line (found converting the
        // shipped confirm/picker/prompt mods).
        let mut removed: Vec<String> = Vec::new();
        let mut commented_out = false;
        for (start, end, method) in &removals {
            let trimmed = line.trim_start();
            if trimmed.starts_with(&format!(".{method}("))
                && line[*end..].trim().is_empty()
                && removals.len() == 1
            {
                line = format!(
                    "{}// TODO(convert-mod): .{method}() not supported in rtui: {}",
                    &line[..line.len() - trimmed.len()],
                    trimmed
                );
                commented_out = true;
                break;
            }
            line.replace_range(*start..*end, "");
            removed.push(method.clone());
        }
        if !commented_out {
            for method in removed.iter().rev() {
                line.push_str(&format!(
                    " // TODO(convert-mod): .{method}() removed (not supported)"
                ));
            }
        }

        if scrubbed.contains("localStorage.") {
            report.add(Category::Approximated, "localStorage", line_no,
                "in-memory per session; not persisted across restarts");
        }
        // Bare herdr API / builder calls.
        for call in bare_calls(&scrubbed) {
            if let Some((_, cat, note)) =
                HERDR_APIS.iter().find(|(n, _, _)| *n == call)
            {
                // Only classify if imported from herdr or a known
                // global; a local function with the same name in a
                // mod that never imports it is left alone unless
                // it is one of the unsupported host APIs.
                if herdr_imports.contains(&call)
                    || *cat == Category::NotSupported
                {
                    report.add(*cat, &format!("{call}()"), line_no, note);
                    if *cat == Category::NotSupported {
                        let trimmed = line.trim_start();
                        let starts_call = trimmed.starts_with(&format!("{call}("))
                            || trimmed.starts_with(&format!("await {call}("))
                            || trimmed.starts_with(&format!("return {call}("));
                        if starts_call && !trimmed.starts_with("//") {
                            // `void 0;` keeps statement structure
                            // (e.g. an unbraced `if (...) run(...)`)
                            // valid; a bare comment would not.
                            removing_depth = scrubbed.matches('(').count() as i32
                                - scrubbed.matches(')').count() as i32;
                            if removing_depth <= 0
                                && !trimmed.trim_end().ends_with([';', ','])
                            {
                                removing_chain = true;
                            }
                            let comma = if removing_depth <= 0
                                && trimmed.trim_end().ends_with(',')
                            { "," } else { ";" };
                            line = format!(
                                "{}void 0{comma} // TODO(convert-mod): {call}() not supported in rtui: {}",
                                &line[..line.len() - trimmed.len()],
                                trimmed
                            );
                        }
                    }
                }
            } else if ["div", "v_flex", "h_flex", "text", "paragraph", "button",
                       "list", "table", "pty_pane"]
                .contains(&call.as_str())
            {
                report.add(
                    Category::Supported,
                    &format!("{call}()"),
                    line_no,
                    "builder (fluent + rtui call styles)",
                );
            } else if call == "image" || call == "svg" {
                report.add(
                    Category::Approximated,
                    &format!("{call}()"),
                    line_no,
                    "text placeholder in cells",
                );
            } else if call == "localStorage" {
                report.add(Category::Approximated, "localStorage", line_no,
                    "in-memory per session; not persisted across restarts");
            } else if ["Button", "TextView", "Input", "InputState",
                       "Editor", "EditorState", "ScrollHandle",
                       "Scrollbar", "v_virtual_list", "PathBuilder",
                       "Background", "Popup", "HoverCard", "Popover",
                       "Textarea", "TextareaState",
                       "VirtualListScrollHandle", "Slider",
                       "SliderState", "SliderTrack", "SliderThumb",
                       "SliderIndicator", "Select", "NumberInput"]
                .contains(&call.as_str()) {
                report.add(
                    Category::Approximated,
                    &format!("{call}"),
                    line_no,
                    "gpui-base component approximated as button/paragraph",
                );
            }
        }

        out_lines.push(line);
    }

    let unsupported = report.count(Category::NotSupported);
    let header = format!(
        "// Converted from {input_name} by convert-mod (herdr-app -> herdr-rtui).\n\
         // {unsupported} not-supported finding(s); search TODO(convert-mod).\n\
         // Full report: run convert-mod on the original file.\n"
    );
    Conversion {
        output: header + &out_lines.join("\n") + "\n",
        report,
    }
}

/// Node builtins gallery mods import from sibling files. The
/// rtui runtime resolves them to stub modules: pure helpers
/// work approximately, file/process access degrades.
fn is_node_builtin(m: &str) -> bool {
    matches!(
        m,
        "fs" | "fs/promises" | "node:fs" | "node:fs/promises" | "path"
            | "node:path" | "os" | "node:os" | "buffer" | "node:buffer"
            | "crypto" | "node:crypto" | "child_process"
            | "node:child_process" | "url" | "node:url" | "util"
            | "node:util" | "events" | "node:events"
    )
}

fn node_builtin_note(m: &str) -> (Category, &'static str) {
    match m {
        "child_process" | "node:child_process" => (
            Category::NotSupported,
            "mods cannot spawn processes in rtui; import resolves to a stub that throws on use",
        ),
        "path" | "node:path" | "url" | "node:url" | "util" | "node:util"
        | "events" | "node:events" => (
            Category::Approximated,
            "pure helpers approximated by rtui stub module",
        ),
        _ => (
            Category::Approximated,
            "rtui stub module: reads degrade to empty, writes throw; no file access",
        ),
    }
}

fn extract_import_module(line: &str) -> Option<String> {
    let from = line.rfind("from")?;
    let rest = &line[from + 4..];
    let q = rest.find(['"', '\''])?;
    let quote = rest[q..].chars().next()?;
    let end = rest[q + 1..].find(quote)?;
    Some(rest[q + 1..q + 1 + end].to_string())
}

fn extract_import_names(line: &str) -> Vec<String> {
    let (Some(open), Some(close)) = (line.find('{'), line.find('}')) else {
        return Vec::new();
    };
    if close <= open {
        return Vec::new();
    }
    line[open + 1..close]
        .split(',')
        .map(|s| {
            s.trim()
                .split_whitespace()
                .next()
                .unwrap_or("")
                .to_string()
        })
        .filter(|s| !s.is_empty())
        .collect()
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut input: Option<String> = None;
    let mut output: Option<String> = None;
    let mut report_path: Option<String> = None;
    let mut json = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-o" | "--output" => {
                i += 1;
                output = args.get(i).cloned();
            }
            "--report" => {
                i += 1;
                report_path = args.get(i).cloned();
            }
            "--json" => json = true,
            "-h" | "--help" => {
                println!(
                    "convert-mod <input.js> [-o <output.js>] [--report <file>] [--json]\n\
                     Exit: 0 nothing unsupported, 2 unsupported findings, 1 error."
                );
                return ExitCode::from(0);
            }
            other if !other.starts_with('-') && input.is_none() => {
                input = Some(other.to_string());
            }
            other => {
                eprintln!("convert-mod: unknown argument {other}");
                return ExitCode::from(1);
            }
        }
        i += 1;
    }
    let Some(input) = input else {
        eprintln!("usage: convert-mod <input.js> [-o <output.js>] [--report <file>] [--json]");
        return ExitCode::from(1);
    };
    let src = match std::fs::read_to_string(&input) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("convert-mod: cannot read {input}: {e}");
            return ExitCode::from(1);
        }
    };
    let conv = convert(&src, &input);
    let report = if json {
        conv.report.render_json(&input)
    } else {
        conv.report.render_text(&input)
    };
    match &output {
        Some(path) => {
            if let Err(e) = std::fs::write(path, &conv.output) {
                eprintln!("convert-mod: cannot write {path}: {e}");
                return ExitCode::from(1);
            }
        }
        None => print!("{}", conv.output),
    }
    match &report_path {
        Some(path) => {
            if let Err(e) = std::fs::write(path, &report) {
                eprintln!("convert-mod: cannot write {path}: {e}");
                return ExitCode::from(1);
            }
        }
        None => {
            if output.is_some() {
                println!("{report}");
            } else {
                eprintln!("{report}");
            }
        }
    }
    if conv.report.count(Category::NotSupported) > 0 {
        ExitCode::from(2)
    } else {
        ExitCode::from(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = "\
import { View, div, image } from \"gpui-kit\";\n\
import { v_flex, Button } from \"gpui-base\";\n\
import { agents, theme, exec, notify } from \"herdr\";\n\
export default class M extends View {\n\
  render(cx) {\n\
    return v_flex().p(16).gap(12).bg(theme().background)\n\
      .child(div().font_semibold().child(\"agents: \" + agents().length))\n\
      .child(image(\"icons/x.svg\").w(18).h(18))\n\
      .child(Button.new(\"go\").rounded(6).cursor_pointer()\n\
        .hover((s) => s.bg(\"#ffffff\"))\n\
        .on_click(async (_e, cx) => {\n\
          await exec(\"ls\", []);\n\
          notify({ title: \"done\" });\n\
          cx.notify();\n\
        })\n\
        .child(\"Go\"));\n\
  }\n\
}\n";

    #[test]
    fn classifies_all_four_categories_with_lines() {
        let conv = convert(FIXTURE, "fixture.js");
        let r = &conv.report;
        assert!(r.count(Category::Supported) > 0, "{}", r.render_text("f"));
        assert!(r.count(Category::Converted) >= 2, "gpui imports");
        assert!(r.count(Category::Approximated) > 0, "styles/agents");
        assert!(r.count(Category::NotSupported) >= 4, "hover/exec/notify/rounded/cursor");
        let text = r.render_text("fixture.js");
        for heading in ["Supported", "Converted", "Approximated", "Not supported"] {
            assert!(text.contains(heading), "{text}");
        }
        assert!(text.contains("exec()"), "{text}");
        assert!(text.contains("line 12"), "exec line number: {text}");
        let json = r.render_json("fixture.js");
        assert!(json.contains("\"not_supported\""), "{json}");
    }

    #[test]
    fn rewrites_imports_and_marks_unsupported() {
        let conv = convert(FIXTURE, "fixture.js");
        assert!(conv.output.contains("from \"ratatui-shell\""), "{}", conv.output);
        assert!(!conv.output.contains("gpui-kit"), "{}", conv.output);
        assert!(conv.output.contains("TODO(convert-mod)"), "{}", conv.output);
        // Unsupported statements commented, not silently dropped.
        assert!(conv.output.contains("exec(\"ls\""), "{}", conv.output);
        assert!(conv.output.contains("// TODO(convert-mod): exec()"), "{}", conv.output);
        // Supported code survives.
        assert!(conv.output.contains("agents().length"), "{}", conv.output);
        assert!(conv.output.contains("cx.notify()"), "{}", conv.output);
    }

    #[test]
    fn clean_mod_has_no_unsupported() {
        let src = "import { v_flex, text } from \"ratatui-shell\";\n\
                   export default v_flex([text(\"hi\")], { gap: 1 });\n";
        let conv = convert(src, "clean.js");
        assert_eq!(conv.report.count(Category::NotSupported), 0);
    }

    #[test]
    fn unknown_module_and_method_are_listed() {
        let src = "import { x } from \"left-pad\";\n\
                   export default div().frobnicate(1).child(\"hi\");\n";
        let conv = convert(src, "u.js");
        let text = conv.report.render_text("u.js");
        assert!(text.contains("left-pad"), "{text}");
        assert!(text.contains(".frobnicate()"), "{text}");
    }
    #[test]
    fn shipped_mod_components_are_approximated_not_unsupported() {
        // Patterns from herdr-app defaults/mods: InputState/Input,
        // ScrollHandle, localStorage, cx.stop_propagation/focus_handle.
        let src = "import { InputState, Input, ScrollHandle } from \"gpui-base\";\n\
            const input = InputState.new({ placeholder: \"x\" });\n\
            input.on(\"change\", () => localStorage.setItem(\"k\", input.value()));\n\
            const scroll = ScrollHandle.new(); scroll.scroll_to_item(1);\n\
            export default div().flex().border_t(1).overflow_y_scrollbar()\
              .on_click((_e, cx) => cx.stop_propagation())\
              .child(Input.new(input));\n";
        let conv = convert(src, "shipped.js");
        let text = conv.report.render_text("shipped.js");
        assert!(text.contains("localStorage"), "{text}");
        for bad in [".on()", ".value()", ".flex()", ".border_t()",
                    ".stop_propagation()", ".scroll_to_item()"] {
            assert!(!conv.report.findings.iter().any(|f|
                f.category == Category::NotSupported && f.item == bad),
                "{bad} must not be unsupported: {text}");
        }
    }

    #[test]
    fn removals_do_not_corrupt_unicode_or_nested_chains() {
        // From shipped confirm/agents/picker mods: nested
        // .hover((s) => s.opacity(..)) plus multi-byte chars
        // before a removal used to corrupt the converted line.
        let src = "import { run } from \"herdr\";\n            export default div().child(\"Go to… └\")\
            .rounded(5).cursor_pointer()\
            .hover((s) => s.opacity(0.88))\
            .on_click(() => {}).child(\"Esc\");\n\
            if (x)\n              run(\"tab.close\");\n";
        let conv = convert(src, "u.js");
        assert!(conv.output.contains(".on_click(() => {}).child(\"Esc\");"),
            "{}", conv.output);
        assert!(!conv.output.contains(".rounded(5)"), "{}", conv.output);
        assert!(conv.output.contains("void 0; // TODO(convert-mod): run()"),
            "{}", conv.output);
    }

    #[test]
    fn gallery_node_imports_and_components_classified() {
        let src = "import { Popup, Textarea } from \"gpui-base\";\n\
            import * as fs from \"fs/promises\";\n\
            import { spawn } from \"child_process\";\n\
            export default div().child(Popup.new(\"t\", div()));\n";
        let conv = convert(src, "gallery.js");
        let text = conv.report.render_text("gallery.js");
        assert!(text.contains("fs/promises"), "{text}");
        assert!(conv.report.findings.iter().any(|f|
            f.category == Category::NotSupported
                && f.item.contains("child_process")), "{text}");
        assert!(!conv.report.findings.iter().any(|f|
            f.category == Category::NotSupported
                && f.item.contains("Popup")), "{text}");
    }

    #[test]
    fn multiline_unsupported_call_fully_commented() {
        // Gallery mods: openOverlay({ ... }) spanning lines.
        let src = "import { openOverlay } from \"herdr\";\n\
            openOverlay({ mod: \"x\", props: {\n\
              title: \"Delete?\",\n\
            } });\n\
            export default div().child(\"ok\");\n";
        let conv = convert(src, "g.js");
        assert!(conv.output.contains("void 0; // TODO(convert-mod): openOverlay()"),
            "{}", conv.output);
        assert!(conv.output.contains("// TODO(convert-mod):")
            && conv.output.contains("title:"),
            "{}", conv.output);
        assert!(conv.output.contains("export default div()"), "{}", conv.output);
        assert!(!conv.output.lines().any(|l| l.trim_start().starts_with("title:")),
            "orphaned line left: {}", conv.output);
    }

    #[test]
    fn unsupported_promise_chain_fully_commented() {
        // External mods: exec(...) newline .then/.catch chain.
        let src = "import { exec, div } from \"herdr\";\n\
            exec(\"git\", [])\n\
              .then((r) => r.code)\n\
              .catch((e) => String(e));\n\
            export default div().child(\"ok\");\n";
        let conv = convert(src, "g.js");
        assert!(conv.output.contains("void 0; // TODO(convert-mod): exec()"),
            "{}", conv.output);
        assert!(!conv.output.lines().any(|l| {
            let t = l.trim_start();
            t.starts_with(".then") || t.starts_with(".catch")
        }), "orphaned chain left: {}", conv.output);
        assert!(conv.output.contains("export default div()"), "{}", conv.output);
    }
}
