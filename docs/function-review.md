# Function review (issue #32)

Audit of every herdr-rtui function against its documented claim,
run locally on 2026-12-12 against the v0.2.0 tree (plus the
unreleased demo/pane-focus fix). Method: unit tests, `--help`
flag-by-flag smoke tests, a `--snapshot` of every mod, converter
runs, config checks, `npm pack --dry-run`, and live-URL checks.
Interactive TUI behaviour (keys/mouse) is covered by unit tests and
prior PTY smoke tests, not re-driven here; live-`hc` behaviour was
verified earlier against upstream hc 0.1.23 and is not re-verified
in this audit (no hc on the audit machine — which is itself how the
demo path was exercised).

## Results

| Function | Status | Evidence | Limit / note |
| --- | --- | --- | --- |
| Unit tests (default, QuickJS) | ✅ pass | `cargo test --workspace`: 94 passed (8 convert-mod + 34 herdr-rtui + 52 ratatui-shell) | — |
| Unit tests (no QuickJS) | ✅ pass | `cargo test --workspace --no-default-features`: 66 passed (8+33+25) | JSON mods only in this build |
| `--help` / `-h` | ✅ | Grouped USAGE/RUN/CONFIG/DIAGNOSTICS/KEYS/EXAMPLES, exit 0, pipe-safe | Says "never starts an hc server" — see bug 5 |
| `--version` / `-V` | ✅ | `herdr-rtui 0.2.0`, exit 0 | — |
| `--changelog` | ✅ | Embedded changelog printed, exit 0, pipe-safe | Shows Unreleased first until next release |
| `--skill` | ✅ | Agent skill text printed, exit 0 | — |
| `--check` (demo) | ✅ | Config report, demo reason, terminals/machines, mod tree, `check: ok`, exit 0 | Broken-pipe panic when piped to `head` — bug 2 |
| `--check` (no hc) | ✅ | Lists socket candidates tried + numbered next steps to get a real terminal | Exit 0 even though no real terminal — by design, but see bug 3 |
| `--snapshot --demo` | ✅ | One 100×30 frame, Zellij connected borders, tab + status bars | Broken-pipe panic — bug 2 |
| `--demo` | ✅ | Forces demo, socket not probed, labelled in UI | — |
| `--mod <path>` | ✅ | Clock mod snapshots; missing file exits 1 with clear error | — |
| `--session` / `--socket` | ✅ | Accepted; bogus socket falls back to labelled demo with candidates listed | — |
| `--config <path>` | ⚠️ | Valid settings applied (theme/border/padding/sidebar/split, unknown keys reported ignored) | Shipped `config.example.json` fails — bug 1; bad/missing config exits 0 — bug 3 |
| `--app-home` | ✅ | Accepted, reported in `--check` | — |
| `--theme` | ⚠️ | Presets apply; unknown theme reported in `--check` (`config error: … keeping graphite`) | Exit 0 despite error; silent in `--snapshot` — bug 3 |
| `--border-style` | ⚠️ | rounded/plain/heavy/double/none render; heavy verified in snapshot | Invalid value: error in `--check`, exit 0, silent fallback in snapshot — bug 3 |
| `--padding 0\|1\|2` | ⚠️ | Applies (snapshot widens) | `9`/`abc`: error in `--check`, exit 0 — bug 3 |
| `--no-tab-bar` / `--no-status-bar` | ✅ | Bars hidden, frame expands to fill 30 rows | — |
| `--no-config` | ✅ | Config files ignored, reported | — |
| Unknown flag / missing value | ✅ | Exit 2 with usage / `--theme needs a name` | — |
| Config precedence + unknown keys | ✅ | `--config` file applied over homes; `unknown_key_xyz` reported ignored | Duplicate entries in "config applied" list (border_style/padding listed twice) — cosmetic |
| Layout presets (6) | ✅ | `layouts/*.json` all valid JSON; 6 `layout-*` mods snapshot | Layout *structure* not applied by host (documented); mod is the layout |
| Example/layout mods (23) | ✅ | 22 runnable mods `--snapshot --demo` exit 0, 30 lines each; `example-convert/input.js` also loads as a mod (30 lines) | "23 mods" counts the converter fixture; 22 are runnable mods |
| Gallery | ✅ | <https://shawn111.github.io/herdr-rtui/gallery.html> HTTP 200, "Mods (23)", 23 preview PNGs in `assets/gallery/` | Previews may lag the newest frame changes |
| Project page | ✅ | <https://shawn111.github.io/herdr-rtui/> HTTP 200, links gallery/guide/issues | — |
| README page links (#31) | ✅ fixed in this change | Prominent Project page / Mod gallery / User guide / Releases links near the top; all four URLs verified HTTP 200 | — |
| Releases page | ✅ | <https://github.com/shawn111/herdr-rtui/releases> HTTP 200 | — |
| Asciinema preview link | ✅ | HTTP 200 at audit time | Unclaimed casts may expire (README already warns) |
| convert-mod report | ✅ | Fixture: 7 supported / 2 converted / 13 approximated / 5 not supported, line numbers, exit 2 | — |
| convert-mod `-o` output | ✅ | Converted file loads and snapshots in rtui (exit 0) | Unsupported calls become `TODO(convert-mod)` comments |
| convert-mod `--json` / `--report` | ✅ | JSON report to stdout (with `-o`) or `--report` file; without `-o`, converted JS to stdout and report to stderr | Documented example uses `--json --report` together, which works |
| convert-mod clean input / missing file | ✅ | Clean input exit 0; missing file exit 1 with clear error | — |
| npm package build | ✅ | `npm pack --dry-run`: 7 files, 4.2 kB; all JS `node --check` clean; skip-download install exits 0; wrapper without binary exits 1 with reinstall steps | **Not published** — bug 4 |
| Keys: Tab/Shift-Tab, Enter, Esc, j/k, q, r | ✅ (tests) | Unit tests + prior PTY smoke: focus cycle sidebar→mod→PTY, demo typing echoes labelled not sent | Not re-driven interactively in this audit |
| Mouse: click focus, select+copy (OSC 52), drag resize | ✅ (tests) | Unit tests for hit-testing/clamps/persistence; guide documents keys | OSC 52 support varies by terminal (documented) |
| Legacy hotkeys mod | ✅ | Snapshots; prefix `ctrl+b` documented | Some legacy actions unsupported, listed in mod panel |
| Files + git-diff mod | ✅ | Snapshots; path-guard tests (traversal/symlink) pass | Read-only, unstaged diff only |
| Changelog viewer mod | ✅ | Snapshots | No scrolling for long entries |
| Flowchart mod | ✅ | Snapshots | — |
| Compat layer (herdr-app mods) | ✅ | `example-compat` snapshots; compat report in docs | Subset only; unsupported host APIs throw clearly |
| Async mods / timers | ✅ | `example-async`, `example-clock` snapshot; timer tests pass | No async host APIs/fetch |
| ES imports / hot reload | ✅ | `example-imports` snapshots; watcher tests pass | — |
| Live hc (terminals/events/send) | ⚠️ not re-verified | Verified earlier vs upstream hc 0.1.23 (`terminal.read`/`send`, `events.subscribe`) | No hc on audit machine; Windows live transport unverified (demo-only, documented); Termux prebuilt is no-QuickJS (documented) |
| PTY pane | ⚠️ | Demo pane snapshots; focus/typing verified in PTY smoke | Read-polling + line send, not raw `terminal.attach` streaming (documented) |

## Bugs found (not fixed here — separate small issues/PRs)

1. **Shipped `config.example.json` fails `--check`.** It sets
   `"mod": "legacy-hotkeys"`, which resolves to
   `~/.config/herdr-rtui/mods/legacy-hotkeys/main.js`; on a machine
   without that mod installed, `--check --config config.example.json`
   exits 1 (`cannot read …/main.js`). The example should either not
   pin a mod, or fall back with a warning instead of failing.
2. **Broken-pipe panic in `--check` and `--snapshot`.**
   `herdr-rtui --check | head` and `--snapshot | head` panic with
   `failed printing to stdout: Broken pipe` and exit 101.
   `--help` and `--changelog` are already pipe-safe; check/snapshot
   should be too.
3. **Config errors exit 0.** Invalid `--theme`/`--border-style`/
   `--padding`, malformed JSON config, and a missing `--config` file
   all print `config error: …` in `--check` but still exit 0 with
   `check: ok`, and are silent in `--snapshot`. Scripts cannot
   detect a broken config. (Demo fallback exiting 0 is fine; a
   user-supplied broken config should not.)
4. **npm install is documented but not published.** README ("Install
   via npm (easiest)") and the user guide lead with
   `npm install -g herdr-rtui` / `npx herdr-rtui`, but the registry
   returns 404 for `herdr-rtui` — publishing still needs an
   `NPM_TOKEN`. Until then the docs should say "coming soon" or lead
   with release archives, so users do not hit a dead end.
5. **hc is never auto-launched.** By design today ("never starts an
   hc server" in `--help`, README, and guide), but the user
   expectation is that running herdr-rtui brings up a real terminal.
   Auto-launch (start core / create a terminal when no socket
   answers, opt-out flag) needs its own issue and design.

## Minor / cosmetic

- `--check` "config applied" list duplicates `border_style` and
  `padding` (once bare, once as `key=value (settings)`).
- "23 mods" includes the `example-convert` converter fixture;
  22 mods are runnable. Gallery/README wording could say so.
- Gallery preview PNGs predate the latest frame (tab/status bars,
  demo-reason text) and should be regenerated.
