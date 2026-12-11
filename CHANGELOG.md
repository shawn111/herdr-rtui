# Changelog

## 0.1.0 — unreleased (gated on a real `hc` test)

> **Release gate:** do not tag `v0.1.0` until herdr-rtui has been
> verified against a real, running herdr-core (`hc`) — issue #3.
> See [docs/release-checklist.md](docs/release-checklist.md).
> Until then this section describes the intended first release, not
> a published one.

First release of herdr-rtui: a Ratatui terminal client for
herdr-core (`hc`) that draws character cells only — no GPU, no
X11/Wayland — for headless / no-GPU machines and SSH sessions.
Live state stays in headless herdr-core; this is a thin, fast
view on it, with JavaScript mods.

### Added

- TUI with terminal sidebar, machine list, status bar; clearly
  labelled demo data when no `hc` socket answers.
- `ratatui-shell` JS mod runtime (QuickJS): declarative builders
  (`v_flex`, `h_flex`, `div`, `text`, `paragraph`, `button`,
  `list`, `table`, `pty_pane`), ES module imports
  (`"herdr"`, `"ratatui-shell"`, `"gpui-kit"` / `"gpui-base"`
  aliases, relative files), hot reload keeping the last good
  tree on error, JSON-tree mods in the `--no-default-features`
  build (no C compiler needed).
- `herdr` mod bindings: `terminals()`, `machines()`, `source()`,
  `live()`, `selected()`, `focused()`.
- Button click dispatch (mouse capture, hitboxes) plus keyboard
  navigation: select, focus pane, refresh, quit.
- PTY pane: selected terminal output via `terminal.read`
  polling, whole-line submit via `terminal.send`, demo echo
  when offline.
- Async mods: render-function exports, host-driven
  `setTimeout` / `setInterval` / `sleep()`, top-level await,
  bounded timers and interrupt limits so a runaway mod cannot
  hang the UI.
- Live updates via a real `events.subscribe` connection:
  heartbeat liveness, reconnect with backoff, burst coalescing,
  selection preserved by terminal address.
- gpui-shell compatibility layer: herdr-app fluent builder
  chains, `View` subclass with `cx.notify()`, fluent
  `.on_click(fn)`, pixel-to-cell style mapping, hex colors on
  cells, unknown/GPU-only methods degrade as no-ops,
  `agents()` / `spaces()` derived from the terminal snapshot.
- `convert-mod` tool: converts a herdr-app mod to a
  ratatui-shell mod and reports **Supported / Converted /
  Approximated / Not supported** findings with line numbers and
  suggested replacements. Nothing is silently dropped;
  unsupported code is marked `TODO(convert-mod)`.
  Exit codes: 0 = nothing unsupported, 2 = unsupported
  findings, 1 = usage/IO error.
- Example mods: basic, imports, async clock, compat (fluent),
  convert fixture, JSON-tree.
- `--check` (probe `hc`, load mod, print tree, exit) and
  `--snapshot` (render one 100x30 frame as plain text) for CI.
- CI: unit tests, text snapshot + asciinema recording artifact,
  GitHub Pages project page, release workflow building glibc
  and musl-static x86_64 tarballs with checksums (workflow
  only — no release cut yet).
- Project logo and preview GIF/PNG in the README.

### Known limits

- **Not yet verified against a real `hc`** (issue #3, the
  release gate). Protocol surface is verified against the
  herdr-core schema/docs and mock Unix sockets only:
  `terminal.list`, `machine.list`, `terminal.read`,
  `terminal.send`, `events.subscribe`.
- No raw keystrokes and no `terminal.attach` streaming: that
  needs the framed protocol plus a VT emulator. The pane polls
  `terminal.read` and submits whole lines; `terminal.send`
  waits for a draft / quiet period, so sends can take seconds.
- Compat is a subset: no overlays/dialogs, no images, no
  hover/focus/scroll handlers, alignment ignored,
  `agents()` / `spaces()` / `panes()` are synthesized from the
  terminal snapshot, `props()` is always `{}`.
- `convert-mod` is a line-based scanner, not a JS parser;
  multi-line unsupported calls are reported but may not be
  removed automatically.
- Async mods have timers/promises only — no async host APIs
  (no fetch, no async `hc` calls from mods).
- Terminal output still arrives via `terminal.read` polling;
  events carry facts, not screen bytes.
