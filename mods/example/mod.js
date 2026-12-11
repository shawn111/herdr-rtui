// Example ratatui-shell mod — real JS ES module, evaluated by
// QuickJS. Import style, herdr-app fashion:
//   import { terminals, source, live } from "herdr";
//   import { v_flex, text, ... } from "ratatui-shell";
// ("gpui-kit" / "gpui-base" are aliases for the builders, and
// relative imports like "./helper.js" work too — see
// mods/example-imports/. The old builder globals + `herdr` global
// still work, as does a plain JSON tree, incl.
// --no-default-features builds, where imports are unavailable.)
// Buttons are clickable ("refresh" / "quit" actions); keyboard
// r/q also work. Edit + save while herdr-rtui runs: it hot-reloads.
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
} from "ratatui-shell";

const rows = terminals().map((t) => [t.label, t.detail]);

export default v_flex([
  text("herdr-rtui — character cells, no GPU"),
  paragraph(
    "Table below is terminals() from \"herdr\" — live hc data if " +
    "found, otherwise labelled demo. Source: " + source(), { weight: 1 }
  ),
  div(
    [table([["terminal", "detail"], ...rows])],
    { title: " terminals (terminals()) ", padding: 1, weight: 4 }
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
