// Relative-import example: shared bits live in ./helper.js.
// Editing helper.js while herdr-rtui runs hot-reloads this mod too
// (imported files are watched). Run it with:
//   cargo run -p herdr-rtui -- --mod mods/example-imports/mod.js
import { terminals, live, source } from "herdr";
import { v_flex, text, table, button } from "ratatui-shell";
import { heading, terminalRows } from "./helper.js";

export default v_flex([
  heading(live() ? "live" : "demo: " + source()),
  text("rows built by ./helper.js from terminals()"),
  table([["terminal", "detail"], ...terminalRows(terminals())]),
  button("Refresh (r)", "refresh"),
], { gap: 1 });
