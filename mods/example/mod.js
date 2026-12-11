// Example ratatui-shell mod — real JS ES module, evaluated by
// QuickJS. Import style, herdr-app fashion:
//   import { terminals, source, live } from "herdr";
//   import { v_flex, text, pty_pane, ... } from "ratatui-shell";
// ("gpui-kit" / "gpui-base" are aliases for the builders, and
// relative imports like "./helper.js" work too — see
// mods/example-imports/. The old builder globals + `herdr` global
// still work, as does a plain JSON tree, incl.
// --no-default-features builds, where imports are unavailable.)
// Buttons are clickable ("refresh" / "quit" actions); keyboard
// r/q also work. j/k (or arrows) select a terminal in the
// sidebar, Enter focuses its pty_pane, typing + Enter sends a
// line, Esc unfocuses. Edit + save while herdr-rtui runs: it
// hot-reloads.
import { terminals, source } from "herdr";
import {
  v_flex,
  h_flex,
  div,
  text,
  paragraph,
  button,
  list,
  table,
  pty_pane,
} from "ratatui-shell";

const rows = terminals().map((t) => [t.label, t.detail]);

export default v_flex([
  text("herdr-rtui — character cells, no GPU"),
  paragraph(
    "j/k select, Enter focus pane, Esc unfocus. Source: " + source(),
    { weight: 1 }
  ),
  div(
    [table([["terminal", "detail"], ...rows])],
    { title: " terminals (terminals()) ", padding: 0, weight: 5 }
  ),
  // No argument: the sidebar-selected terminal. pty_pane("t1") or
  // pty_pane({terminal: "t1", scroll: 5}) also work.
  pty_pane({ weight: 5 }),
  h_flex(
    [button("Refresh (r)", "refresh"), button("Quit (q)", "quit")],
    { gap: 2 }
  ),
  list(
    [
      "async mods",
      "live updates via events.subscribe",
      "gpui-shell compat adapter: one mod, both clients",
    ],
    { title: " next ", weight: 4 }
  ),
], { gap: 1 });
