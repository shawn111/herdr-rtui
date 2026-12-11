# Compat + converter test report — real herdr-app mods

Tested 2026-12-11 against herdrdev/herdr-app `defaults/mods/*`
(master at test time): every shipped mod's `main.js` (+ sibling
`.js` files) was downloaded to a scratch dir (not vendored here),
run through `convert-mod --json`, loaded in the rtui compat
runtime (`herdr-rtui --check --demo --no-config --mod <main.js>`),
snapshotted (`--snapshot --demo`), and the converted output was
loaded the same way.

## Result

**All 24 shipped mods load and snapshot in rtui, and all
24 converted outputs load.** Before this pass 8/24
loaded; the fixes below closed the rest.

Converter findings across all mods (distinct items per mod,
summed): 288 supported, 47
converted, 713 approximated,
261 not supported. Counts are distinct
API/method items, not call sites.

| mod | lines | supported | converted | approximated | not supported | compat load | converted load | top unsupported |
|---|---|---|---|---|---|---|---|---|
| agents | 474 | 13 | 2 | 53 | 12 | load+snapshot ✅ | converted load ✅ | run(), .rounded(), .hover(), .self_start() |
| changes | 336 | 14 | 2 | 40 | 18 | load+snapshot ✅ | converted load ✅ | .for(), exec(), watchFolder(), readTextFile() |
| confirm | 53 | 9 | 2 | 19 | 7 | load+snapshot ✅ | converted load ✅ | run(), .rounded(), .cursor_pointer(), .hover() |
| files | 290 | 14 | 2 | 35 | 9 | load+snapshot ✅ | converted load ✅ | .for(), exec(), watchFolder(), .localeCompare() |
| help | 140 | 11 | 2 | 26 | 5 | load+snapshot ✅ | converted load ✅ | .track_focus(), .on_key_down(), .rounded(), .cursor_pointer() |
| machine-add | 402 | 14 | 2 | 34 | 15 | load+snapshot ✅ | converted load ✅ | exec(), readTextFile(), hc(), .rounded() |
| menu | 208 | 13 | 2 | 24 | 7 | load+snapshot ✅ | converted load ✅ | exec(), openOverlay(), run(), .track_focus() |
| new-menu | 109 | 12 | 2 | 31 | 8 | load+snapshot ✅ | converted load ✅ | knownAgents(), .shared(), .rounded(), .hover() |
| pane | 93 | 10 | 2 | 29 | 4 | load+snapshot ✅ | converted load ✅ | .rounded(), .hover(), run(), .on_hover() |
| peek | 102 | 10 | 2 | 25 | 5 | load+snapshot ✅ | converted load ✅ | .rounded(), .cursor_pointer(), .hover(), .frames() |
| picker | 285 | 14 | 2 | 40 | 15 | load+snapshot ✅ | converted load ✅ | .fromEntries(), hc(), run(), .absolute() |
| prompt | 50 | 12 | 2 | 22 | 7 | load+snapshot ✅ | converted load ✅ | run(), .rounded(), .cursor_pointer(), .hover() |
| sheet-pane | 94 | 10 | 2 | 25 | 7 | load+snapshot ✅ | converted load ✅ | .rounded(), .hover(), run(), .on_hover() |
| sheet-side | 202 | 19 | 2 | 43 | 22 | load+snapshot ✅ | converted load ✅ | hc(), .rounded(), .hover(), .cursor_pointer() |
| sheet-tabs | 379 | 15 | 2 | 44 | 30 | load+snapshot ✅ | converted load ✅ | run(), .assign(), .sign(), .track_focus() |
| spaces | 573 | 13 | 2 | 41 | 28 | load+snapshot ✅ | converted load ✅ | .allSettled(), hc(), .all(), .from() |
| tabs | 157 | 11 | 2 | 34 | 11 | load+snapshot ✅ | converted load ✅ | run(), .assign(), .sign(), .rounded() |
| terminals-bar | 188 | 9 | 2 | 30 | 11 | load+snapshot ✅ | converted load ✅ | .relative(), .rounded(), .absolute(), .top() |
| terminals-pane | 62 | 9 | 2 | 22 | 4 | load+snapshot ✅ | converted load ✅ | .rounded(), .cursor_pointer(), .hover(), run() |
| toast | 49 | 11 | 2 | 23 | 6 | load+snapshot ✅ | converted load ✅ | .cursor_pointer(), .hover(), run(), .rounded() |
| win98 | 37 | 12 | 1 | 1 | 0 | load+snapshot ✅ | converted load ✅ |  |
| workspace-chrome | 56 | 10 | 2 | 29 | 11 | load+snapshot ✅ | converted load ✅ | run(), .rounded(), .hover(), .on_mouse_down() |
| workspace-status | 75 | 8 | 2 | 17 | 2 | load+snapshot ✅ | converted load ✅ | .rounded(), run() |
| worktree | 411 | 15 | 2 | 26 | 17 | load+snapshot ✅ | converted load ✅ | readTextFile(), .normalize(), .imul(), .codePointAt() |

## Top unsupported APIs (mods affected)

| count | item |
|---|---|
| 23 | `.rounded()` |
| 22 | `.hover()` |
| 19 | `run()` |
| 18 | `.cursor_pointer()` |
| 10 | `.track_focus()` |
| 10 | `.on_key_down()` |
| 8 | `openOverlay()` |
| 8 | `.absolute()` |
| 7 | `.tooltip()` |
| 7 | `.relative()` |
| 7 | `.top()` |
| 7 | `.on_mouse_down()` |
| 7 | `.opacity()` |
| 6 | `exec()` |
| 6 | `.right()` |
| 5 | `.on_size_change()` |
| 4 | `.mode()` |
| 4 | `readTextFile()` |
| 4 | `hc()` |
| 4 | `.track_scroll()` |

These degrade at runtime (Proxy no-ops / clear throws for host
APIs) rather than crashing: rounded corners, hover, cursor,
focus tracking, key/mouse handlers, overlays, absolute
positioning, tooltips, opacity, `run()`/`exec()`/`hc()` host
calls, file access (`readTextFile`, `watchFolder`). Implementing
overlays, file IO, or exec from mods is deliberately out of
scope for this pass.

## Fixes from this test pass

- Compat runtime stubs for gpui-base components used by shipped
  mods: `InputState`/`Input` (value/placeholder text),
  `EditorState`/`Editor` (text), `ScrollHandle` (inert),
  `Scrollbar`, `v_virtual_list` (range render).
- `PathBuilder` / `Background` / `window.paint_path` inert
  vector-painting stubs (machine-add, sheet-tabs, win98).
- In-memory `localStorage` shim (agents, spaces, tabs,
  sheet-tabs): reads/writes work per session, not persisted.
- Converter false positives removed: `cx.stop_propagation`,
  `cx.focus_handle`, `.flex()`, `.border_t/b/l/r()`,
  `.overflow_y_scrollbar()`, `.spin()`, margins, and
  Input/ScrollHandle/localStorage methods are now
  supported/approximated instead of not-supported.
- Converter removal corruption fixed (found by loading
  converted shipped mods): nested removals
  (`.hover((s) => s.opacity(..))`), multi-byte unicode before a
  removal, and TODO comments shifting byte indices could
  corrupt converted lines; unsupported statement calls now
  become `void 0;` so unbraced `if (...) run(...)` stays valid.

## Gallery (herdr.dev/gallery)

The gallery page as fetched is screenshots + descriptions; the
extracted page carried no downloadable source links for its
entries, so gallery mod/layout code could not be downloaded
from the page itself in this pass. Representative entries
reviewed by description (12): Pull-Requests (`prs` mod),
visual-novel maids, lazuli, Marherdr, Nocturne, Apollo,
Arc-style, robot-rock, NERV console, Pip-Boy, Mexican fiesta,
Heroes/Kingdom Map, Pond, Swiss workspace. Their described
APIs (agent/space lists, panels, overlays/dialogs, images,
animation, quota/file panels) map to the same unsupported
classes above: overlays, images/animation, file/host data.

What was testable as layout/theme JSON: the shipped
`defaults/layouts/{main,terminals,win98}.json` and
`defaults/themes/{atom-one-dark,win98}.json`.

- `main.json`: block/row/column/stack tree referencing mods
  changes, files, sheet-pane, sheet-side, sheet-tabs — all five
  load in rtui (above). No root theme/colors.
- `terminals.json`: theme `graphite` + explicit colors +
  font_size, mods terminals-bar/terminals-pane (both load).
- `win98.json`: theme `win98`, font settings, mod win98 (loads).
- Themes load through rtui config: `--theme atom-one-dark`
  (bg #21252b, fg #abb2bf, accent #61afef) and `--theme win98`
  (bg #c0c0c0, fg #000000, accent #000080) both applied in
  `--check`. Layout *structure* is not applied by rtui (one
  sidebar+panel surface; root theme/colors are read) — known
  config limit.

## Reproduce

```sh
# for each downloaded mod dir:
convert-mod <mod>/main.js --json -o <mod>/converted.js
herdr-rtui --check --demo --no-config --mod <mod>/main.js
herdr-rtui --snapshot --demo --no-config --mod <mod>/main.js
herdr-rtui --check --demo --no-config --mod <mod>/converted.js
```
