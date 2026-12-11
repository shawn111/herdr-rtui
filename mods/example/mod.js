// Example ratatui-shell mod — real JS, evaluated by QuickJS.
// Builder globals mirror gpui-shell names: v_flex, h_flex, div,
// text, paragraph, button, list, table. The `herdr` global carries
// the current herdr-core snapshot: herdr.terminals() /
// herdr.machines() -> [{label, detail}], herdr.source(),
// herdr.live(). Buttons are clickable ("refresh" / "quit" actions);
// keyboard r/q also work. Edit + save while herdr-rtui runs: it
// hot-reloads. (A plain JSON tree as the default export also works,
// incl. --no-default-features builds, where `herdr` is absent.)
const hasHerdr = typeof herdr !== "undefined" && herdr.terminals;
const terminals = hasHerdr
  ? herdr.terminals()
  : [
      { label: "t1", detail: "working (fallback)" },
      { label: "t2", detail: "blocked (fallback)" },
    ];
const rows = terminals.map((t) => [t.label, t.detail]);
const source = hasHerdr ? herdr.source() : "no herdr binding (fallback data)";

export default v_flex([
  text("herdr-rtui — character cells, no GPU"),
  paragraph(
    "Table below is herdr.terminals() — live hc data if found, " +
    "otherwise labelled demo. Source: " + source, { weight: 1 }
  ),
  div(
    [table([["terminal", "detail"], ...rows])],
    { title: " terminals (herdr.terminals()) ", padding: 1, weight: 4 }
  ),
  h_flex(
    [button("Refresh (r)", "refresh"), button("Quit (q)", "quit")],
    { gap: 2 }
  ),
  list(
    [
      "PTY pane for a live terminal attach",
      "async mods",
      "gpui-shell compat adapter: one mod, both clients",
    ],
    { title: " next ", weight: 2 }
  ),
], { gap: 1 });
