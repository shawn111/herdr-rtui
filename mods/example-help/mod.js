// example-help — keybinding help panel.
// Shows: static pretty mod, tables, no state. Pair it with
// mods/legacy-hotkeys for the legacy prefix bindings.
// Run: cargo run -p herdr-rtui -- --mod mods/example-help/mod.js
import { v_flex, div, text, paragraph, table, list } from "ratatui-shell";

export default v_flex([
  text("herdr-rtui keys", { bold: true }),
  div([table([
    ["key", "action"],
    ["j / k, up / down", "select terminal"],
    ["Enter", "focus pty pane"],
    ["Esc", "unfocus / quit"],
    ["type + Enter", "send line (focused)"],
    ["r", "refresh snapshot"],
    ["q", "quit"],
    ["mouse click", "mod buttons"],
  ])], { title: " built-in ", padding: 0, weight: 4 }),
  div([table([
    ["legacy (ctrl+b then)", "action"],
    ["q", "quit (detach)"],
    ["n / p", "next / previous"],
    ["1..9", "select by index"],
    ["h / l", "unfocus / focus"],
    ["b", "toggle sidebar"],
    ["?", "help"],
    ["shift+r", "reload config"],
  ])], { title: " legacy-hotkeys mod ", padding: 0, weight: 4 }),
  paragraph("Edit a mod file and save: it hot-reloads. " +
            "Config: ~/.config/herdr-app/settings.json + keys.json."),
  list(["mods/README.md — all examples",
        "convert-mod — herdr-app mod report"],
       { title: " see also ", weight: 2 }),
], { gap: 1 });
