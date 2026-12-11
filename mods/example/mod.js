// Example ratatui-shell mod — real JS, evaluated by QuickJS.
// Builder globals mirror gpui-shell names: v_flex, h_flex, div,
// text, paragraph, button, list, table. Edit + save while
// herdr-rtui runs: it hot-reloads. (A plain JSON tree as the
// default export also works, incl. --no-default-features builds.)
const agents = [
  ["t1", "working", "build herdr-rtui"],
  ["t2", "blocked", "needs a human"],
  ["t3", "idle", "-"],
];

export default v_flex([
  text("herdr-rtui — character cells, no GPU"),
  paragraph(
    "This panel is mods/example/mod.js rendered by ratatui-shell. " +
    "The sidebar comes from herdr-core (hc) when its socket is found, " +
    "otherwise it is clearly labelled demo data."
  ),
  div(
    [table([["terminal", "status", "task"], ...agents])],
    { title: " agents (example mod data) ", padding: 1 }
  ),
  h_flex(
    [button("Refresh (r)", "refresh"), button("Quit (q)", "quit")],
    { gap: 2 }
  ),
  list(
    [
      "PTY pane for a live terminal attach",
      "import { agents } from \"herdr\" bindings",
      "gpui-shell compat adapter: one mod, both clients",
    ],
    { title: " next " }
  ),
], { gap: 1 });
