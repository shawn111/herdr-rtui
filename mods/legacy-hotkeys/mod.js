// Legacy herdr hotkeys, as a mod.
//
// Legacy herdr (the TUI, herdrdev/herdr) uses a tmux-like prefix
// mode: default prefix ctrl+b, then a key. Defaults verified
// 2026-12-11 against herdrdev/herdr master
// src/config/model.rs (KeysConfig::default) and
// docs/next/website/src/content/docs/configuration.mdx:
//   prefix+q detach, prefix+n/p next/previous tab,
//   prefix+1..9 switch tab, prefix+h/j/k/l pane focus,
//   prefix+tab / prefix+shift+tab cycle pane,
//   prefix+v split vertical, prefix+minus split horizontal,
//   prefix+x close pane, prefix+shift+x close tab,
//   prefix+z zoom, prefix+b toggle sidebar, prefix+? help,
//   prefix+s settings, prefix+r resize mode,
//   prefix+shift+r reload config, prefix+c new tab,
//   prefix+w workspace picker, prefix+g session navigator.
//
// Only bindings with an rtui equivalent are registered below.
// Tabs (#97) are real: prefix+c new tab (spawns shell),
// prefix+n/p cycle, prefix+1..9 select, prefix+x close
// split pane else tab (terminal keeps running), click a
// tab to switch. Splits (#78): prefix+v beside,
// prefix+minus below (demo mode
// adds a labelled demo pane). The rest (close, zoom,
// workspace, pickers, resize, settings) have no rtui action
// yet and are listed in the panel, not silently dropped.
//
// Config: settings.json "prefix" changes the prefix key;
// "hotkeys": false disables mod hotkeys entirely, and
// "hotkeys": {"remap": {"prefix+q": "refresh"},
//             "disable": ["prefix+b"]} remaps/disables singles.
// keys.json bindings win conflicts over these.

import { terminals, source } from "herdr";
import { v_flex, div, paragraph, table } from "ratatui-shell";

export const hotkeys = {
  "prefix+q": "quit", // legacy detach
  "prefix+n": "tab_next", // legacy next tab (#97 real tabs)
  "prefix+p": "tab_prev", // legacy previous tab
  "prefix+1": "tab_select:1", // switch tab 1
  "prefix+2": "tab_select:2", // switch tab 2
  "prefix+3": "tab_select:3", // switch tab 3
  "prefix+4": "tab_select:4", // switch tab 4
  "prefix+5": "tab_select:5", // switch tab 5
  "prefix+6": "tab_select:6", // switch tab 6
  "prefix+7": "tab_select:7", // switch tab 7
  "prefix+8": "tab_select:8", // switch tab 8
  "prefix+9": "tab_select:9", // switch tab 9
  "prefix+j": "select_next", // legacy focus pane down
  "prefix+k": "select_prev", // legacy focus pane up
  "prefix+l": "focus", // legacy focus pane right -> focus pane
  "prefix+h": "unfocus", // legacy focus pane left -> back to list
  "prefix+tab": "select_next", // legacy cycle pane
  "prefix+shift+tab": "select_prev",
  "prefix+b": "toggle_sidebar",
  "prefix+?": "help",
  "prefix+shift+r": "reload_config",
  "prefix+i": "report_issue", // copy+open prefilled report issue
  "prefix+c": "new_tab", // legacy new tab (#97)
  "prefix+x": "close_tab", // legacy close pane, else tab
  "prefix+shift+x": "close_tab", // legacy close tab
  "prefix+v": "split_vertical", // legacy split vertical
  "prefix+minus": "split_horizontal", // legacy split horizontal
};

const UNSUPPORTED = [
  "prefix+z zoom",
  "prefix+w workspace picker, prefix+g navigator, prefix+s settings",
  "prefix+r resize mode, prefix+e scrollback, prefix+[ copy mode",
];

export default function render() {
  const rows = Object.entries(hotkeys).map(([key, action]) => [key, action]);
  return v_flex([
    paragraph("legacy herdr hotkeys (prefix = ctrl+b by default)"),
    paragraph("source: " + source() + " · terminals: " + terminals().length),
    div([table([["key", "action"], ...rows])], { weight: 5 }),
    paragraph("no rtui equivalent yet: " + UNSUPPORTED.join("; ")),
  ]);
}
