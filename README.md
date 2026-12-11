# herdr-rtui

A Ratatui terminal client for **herdr-core (`hc`)**, built for machines
where **herdr-app is too slow**: GPUI/wgpu rendering falls back to
software (llvmpipe) on a 2-core, 8 GB, no-GPU RHEL 8 VM. This client
draws character cells only — no GPUI, no wgpu, no X11/Wayland — and
works over SSH. Live state (terminals, agents) stays in headless
herdr-core; this is a thin, fast view on it, with JS mods.

[![asciicast](https://asciinema.org/a/CNOACekh3KRor9i0.svg)](https://asciinema.org/a/CNOACekh3KRor9i0)

Watch it run: [herdr-rtui --demo on asciinema](https://asciinema.org/a/CNOACekh3KRor9i0)
(recorded 2026-12-11; claim/preserve via the asciinema account link
if it is still unlinked, otherwise it may expire)

Status: **MVP scaffold.** It builds, tests pass, `--check` works.
It has **not** been tested against a real `hc` (none on the build
machine); the hc adapter was tested against a mock Unix socket
speaking the documented protocol. Sidebar data is demo data unless
an hc socket actually answers, and it is labelled as such.

## Layout

```
crates/ratatui-shell/   declarative UiNode tree -> Ratatui cells,
                        QuickJS mod loader (rquickjs), hot reload
crates/herdr-rtui/      the binary: sidebar + mod panel + status bar,
                        hc socket adapter with demo fallback
mods/example/mod.js     real-JS example mod (builder globals)
mods/example-json/      JSON-tree mod (no-JS-engine builds)
.github/workflows/test.yml  CI: build + unit tests + --check smoke,
                        both default and --no-default-features
.github/workflows/snapshot.yml  CI: --snapshot text frame +
                        asciinema recording of the TUI, uploaded
                        as the herdr-rtui-snapshot artifact
```

## Build & run

Needs a Rust toolchain; the default build also needs a C compiler
(gcc/clang) because rquickjs compiles QuickJS.

```sh
cargo run -p herdr-rtui              # TUI: q/Esc quit, r refresh
cargo run -p herdr-rtui -- --check   # no TTY: probe hc, load mod, print tree
cargo run -p herdr-rtui -- --snapshot --demo  # one frame as plain text
cargo run -p herdr-rtui -- --demo    # force demo sidebar data
cargo run -p herdr-rtui -- --mod mods/example-json/mod.js
cargo test
```

Compiler-free / smallest build (JSON-tree mods only):

```sh
cargo build --no-default-features -p herdr-rtui
./target/debug/herdr-rtui --check --mod mods/example-json/mod.js
```

Edit the mod file while the TUI runs — it hot-reloads on save
(mtime polling every 250 ms tick; last good tree is kept on error,
and the status bar shows reload count / last error).

### On Shawn's RHEL 8 VM

- Character cells only, so no GPU / Mesa / Vulkan / font stack, and
  no glibc-2.29+ GUI library chain like herdr-app's official binary.
  Build on the VM itself (or in the AlmaLinux 8 container from the
  existing RHEL 8 workflow) and the glibc floor is the VM's own 2.28.
- Deps are deliberately light: ratatui, crossterm, serde/serde_json,
  rquickjs (optional). Edition 2021.
- If a C compiler is awkward on the VM, use `--no-default-features`
  and JSON-tree mods until QuickJS is worth it.
- First run there: `./target/debug/herdr-rtui --check` — if hc is
  running it should say `hc connected (<socket>)` and list real
  terminals; if it says `demo data (...)`, the reason is in brackets.

## Mods

Default export a tree; builder globals mirror gpui-shell names so a
future adapter can run one mod in both herdr-app and herdr-rtui:

```js
const agents = [["t1", "working"], ["t2", "blocked"]];
export default v_flex([
  text("hello"),
  table([["terminal", "status"], ...agents]),
  button("Refresh", "refresh"),
], { gap: 1 });
```

Nodes: `v_flex`, `h_flex`, `div`, `text`, `paragraph`, `button`,
`list`, `table`. `gap`/`padding` are cells, not pixels. Unknown node
types render as a visible placeholder instead of crashing.
Not yet: `import { agents } from "herdr"`, async mods, click
dispatch (`on_click` is recorded only), PTY panes.

## herdr-core surface: verified vs unverified

Verified 2026-12-11 against public master of
[herdrdev/herdr-core](https://github.com/herdrdev/herdr-core) and
[herdrdev/herdr-app](https://github.com/herdrdev/herdr-app)
(GitHub API + raw files; both Apache-2.0):

- `schema/hc.openrpc.json` + `schema/README.md`: the hc API is
  OpenRPC; `hc schema` or the `rpc.discover` method returns it from a
  running core. Plain mode is JSON-RPC 2.0, one message per line,
  over a Unix socket; `hc connect` speaks it over stdin/stdout
  (`ssh box hc connect`). Schema README example:
  `terminal.list` → `{terminals:[...], hidden_finished, machines:[]}`.
- 47 RPC methods, including `hello`, `terminal.list`, `terminal.read`,
  `terminal.send`, `terminal.attach`, `machine.list`, `machine.exec`,
  `network.status`, `network.invite.create/list/cancel`,
  `events.subscribe`, `rpc.discover`.
- There is **no** `agents.list` / `spaces.list` RPC. `agents()`,
  `spaces()`, `terminals()`, `exec()`, `hc()` are **herdr-app mod
  APIs** (`api/herdr.d.ts`, 564 lines), and default mods
  (`defaults/mods/*/main.js`) import them from `"herdr"` and UI
  builders from `"gpui-kit"` / `"gpui-base"`. herdr-shell
  (`crates/herdr-shell`) is the QuickJS host for those mods.
- `docs/commands.md` (675 lines, generated): `hc ls`, `hc run --on`,
  `hc attach`, `hc exec`, `hc send`, `hc read`, `hc connect`,
  `hc schema`, `hc machine ls`, … No `hc invite` CLI listed there,
  though `network.invite.*` exists in RPC.
- Socket paths (`docs/security.md`): `$HC_SOCKET` overrides; else
  `$XDG_RUNTIME_DIR/herdr-core/<session>.sock`, else
  `/run/user/<uid>/herdr-core/…`, else
  `~/.local/state/herdr-core/<session>/`. Session from `$HC_SESSION`,
  default `default`.

Unverified / not claimed:

- Exact field names inside `terminal.list` entries — not exercised
  against a live hc. The adapter decodes defensively
  (name/address/id/title, status/state/…) and falls back to raw JSON.
- Framed mode / `terminal.attach` streaming, `events.subscribe`
  payloads, invite expiry, non-admin peer rights.
- Anything in the Google AI Mode proposal beyond the above
  (crate layout, compatibility claims) — treated as design input,
  not fact.

The adapter never starts an hc server and never shells out to `hc`;
it only connects to an existing socket, with an 800 ms read timeout.

## Next steps (not in this MVP)

1. **Live hc test on the VM** — `--check`, then fix entry decoding
   to the real `terminal.list` shape.
2. **PTY pane** — `terminal.attach` framed stream in a pane
   (portable-pty/vt100-style cell buffer), so a terminal is usable,
   not just listed.
3. **`herdr` bindings for mods** — `agents()`/`terminals()` backed
   by `terminal.list` + `events.subscribe`; module imports instead
   of builder globals.
4. **gpui-shell compat adapter** — shared JS `ui.js` + Proxy for
   unknown style methods, pixel→cell normalisation, so one mod runs
   in herdr-app and herdr-rtui across upgrades.
5. **Herd transport / chat / Gitea swarm mods** — deliberately not
   in the MVP. Herd membership (`network.*`) is the leading
   discovery/transport candidate for a human+bot chat mod; Gitea
   issue/Runner coordination is a separate mod/service on top.

## How this was built — true vibe coding

This project was not planned in a doc. It happened in one evening
of talking, mostly by voice from a phone, on 2026-12-11.

It started in a chat about AI swarms: Gitea issues as a task board,
Gitea Runner starting agents ("Kitty Runner" was a typo — voice
typing is part of the process), how to avoid annoying agent noise,
labelling live chat and cleaning it up when an agent is done, and
whether a Herdr-app mod could be an intranet P2P chat for humans
and bots together.

Then the real constraint landed: **herdr-app is too slow in my VM.**
2 cores, 8 GB, no GPU, RHEL 8. I had already rebuilt herdr-app for
glibc 2.28 (herdrdev/herdr-app#1634), so it would start — it just
wasn't pleasant to use. A GPU app on software rendering is the
wrong shape for that machine.

So instead of forking herdr-app, I took a Google AI Mode
conversation I'd been having — "is it possible build an herdr-tui
built also support mod but just for ratatui", "I like 1+3",
"could we create ratatui-shell", "or a whole new project?" — and
dropped the link into the chat: *instead herdr-app, how about this?*

From there it was pure vibe coding, in the honest sense:

- I said "scaffold the herdr-rtui MVP for me", and Muse
  (Meta's personal agent) checked what herdr-core actually exposes
  before building on a guess, then scaffolded this workspace:
  ratatui-shell, the TUI, QuickJS mods with hot reload, an hc
  adapter with clearly-labelled demo fallback, and unit tests.
- I said "create a repo for it" — public. The GitHub connector
  couldn't create it (403), so it was created through my browser
  as shawn111, and the files were uploaded the same way, directory
  by directory, because connector push was blocked too. Even
  `.gitignore` had to be recreated in the web editor. Nothing about
  that was clean; it worked anyway.
- I said "also build GitHub action to unit test" — so CI runs
  `cargo build` + `cargo test` on every push. First run: green.
- I said "use GitHub action to do for it and take snapshot maybe
  with asciinema" — so `--snapshot` was added, and a second
  workflow records the real TUI with asciinema and uploads
  `snapshot.txt`, `check.txt`, and `herdr-rtui.cast` as an artifact.
  First snapshot run: green in 38s.
- And then: "update the readme about how we built the project.
  For me it is a true vibe coding." So this section exists.

No roadmap meeting, no spec, no pretending the AI-generated parts
were hand-crafted line by line. A human with a slow VM and a
direction, talking to AIs, steering, correcting typos and wrong
turns ("Heather Cole" was herdr-core's herd invite, not a person),
insisting on tests and a snapshot so it had to prove itself in CI.

What it is not, yet: tested against a real `hc` on my VM. That is
the next step, and it may break assumptions in the adapter. The
vibe got it built; verification is what will make it real.

— Shawn (shawn111), 2026-12-11
