# Upstream alignment: herdr-rtui vs herdr-app

Audit for issue #45, 2026-12-12. Source: public GitHub API tree of
`herdrdev/herdr-app` (`master`, 1,735 paths) plus raw `Cargo.toml`,
`AGENTS.md`, `api/herdr.d.ts`, `docs/mods.md`, `justfile`, and
`.github/workflows/ci.yml`. No upstream code was cloned or vendored.

Goal: keep herdr-rtui shaped like herdr-app where the shape is shared
(config, mods, API surface, naming, workflow), so a future merge-back
upstream is a move, not a rewrite — while keeping the deliberate
difference: Ratatui character cells instead of GPUI pixels, for
headless / no-GPU machines.

## Short answer

Yes, mostly. Config paths, mod layout, license, changelog/agents/skill
conventions, and the QuickJS mod model already follow herdr-app. The
divergences are: crate naming (`ratatui-shell` vs `herdr-shell`),
no root package / `src/` app crate, shipped defaults at repo root
(`mods/`, `layouts/`) instead of `defaults/`, no locked `api/*.d.ts`,
Rust edition 2021 vs 2024, and a few missing community files
(`CONTRIBUTING.md` added with this audit; `SECURITY.md`, issue
templates, `deny.toml`, `justfile` still missing).

## Mapping

| Area | herdr-app | herdr-rtui | Status |
| --- | --- | --- | --- |
| License | Apache-2.0, root `LICENSE`, `license.workspace` | Apache-2.0, root `LICENSE`, workspace license | aligned |
| Workspace | Root package `herdr-app` + `crates/ghostty-sys`, `crates/herdr-shell`; vendored GPUI excluded | Virtual workspace: `crates/herdr-rtui`, `crates/ratatui-shell`, `crates/convert-mod` | close — same `crates/` idea, no root `src/` app |
| App entry | `src/main.rs` + modules (`settings.rs`, `keys.rs`, `layout.rs`, `mods.rs`, `hc.rs`, `terminal.rs`, …) | `crates/herdr-rtui/src/{main,config,hc}.rs` (main.rs ~2,500 lines) | close — same names where shared (`hc`), `config` vs `settings`/`keys` split |
| Shell / mod engine | `crates/herdr-shell` (QuickJS engine, host API, component registry) | `crates/ratatui-shell` (loader/render/workspace) | divergent name, same role — rename candidate, see steps |
| Terminal backend | `crates/ghostty-sys` + GPUI/wgpu vendored | crossterm + ratatui, no GPU | divergent by design — do not change |
| Mod API types | `api/herdr.d.ts` + `api/gpui-kit.d.ts`, locked copies in `api/released/`, compat check in CI | No `api/`; API documented in guide/skill, compat via converter report | divergent — biggest merge-back gap |
| Shipped defaults | `defaults/{mods,layouts,themes,keys.json,keys.macos.json,programs.json,AGENTS.md,herdr.d.ts}` built into app, written to app home | `mods/`, `layouts/` at root; `config.example.json`, `keys.example.json`; themes are built-in presets | close content, divergent location/naming |
| Mod format | `defaults/mods/<name>/{main.js,mod.json}` | `mods/<name>/{mod.js,mod.json}` (some `main.js`) | close — entry filename differs |
| Layouts | `defaults/layouts/{main,terminals,win98}.json` | `layouts/{herdr,terminals,code,board,pasture,1998}.json` | aligned concept, own preset names |
| App home / config | `~/.config/herdr-app` with `settings.json`, `keys.json`, `themes/`, `layouts/`, `mods/` | Reads herdr-app home, layered rtui home above it; same file names/keys, rtui extensions marked | aligned |
| Keys | `defaults/keys.json` + `keys.macos.json`, chord → command | `keys.example.json`, herdr-app chord spelling parsed | close — no macOS variant file |
| Agent docs | Root `AGENTS.md`, `defaults/AGENTS.md` written to user home, `src/SKILL.md` via `--skill` | Root `AGENTS.md`, `skills/herdr-rtui/SKILL.md` via `--skill` | aligned idea, skill path differs |
| Docs | `docs/{mods,commands,labels,security}.md`, guide is `defaults/AGENTS.md` | `docs/user-guide.md` + gallery/report pages | close |
| Community files | `CONTRIBUTING.md`, `SECURITY.md`, `.github/ISSUE_TEMPLATE/{bug,mod-api,config}.yml`, `dependabot.yml` | PR template only (CONTRIBUTING added in this audit) | divergent — cheap to fix |
| CI | `.github/workflows/{ci,release}.yml`, pinned Rust 1.95.0, cargo-deny, concurrency cancel | `test/snapshot/pages/npm-publish/release.yml`, no toolchain pin, no deny | close — naming/pinning differ |
| Rust edition | 2024, `publish = false` workspace | 2021 | divergent — bump when toolchain allows |
| Style config | No `rustfmt.toml`/`clippy.toml` (defaults), `justfile` task runner, `deny.toml` | No rustfmt/clippy config (defaults), scripts/ + workflows | aligned on style defaults |
| Tests | Root `tests/` integration (api_lock, kitchen_sink, skill, commands) + crate tests | Unit tests in crates, snapshot CI over every mod | close — no root integration dir |
| Distribution | `distribution/` installers, `scripts/install-*` | GitHub Releases + npm package + Termux script | close, different channels |

## What NOT to change

- **Ratatui vs GPUI.** No GPUI/wgpu/X11/Wayland dependency, no pixel
  layout, no vendored crates. That is the product difference.
- **Cell approximations.** Pixel→cell conversion, unsupported-API
  reporting in the converter, and demo fallback stay honest limits,
  not upstream-parity bugs.
- **rtui config extensions** (`border_style`, `padding`,
  `auto_launch_hc`, …) stay, marked as extensions; upstream keys keep
  upstream meaning.
- **Own preset/mod names** where they are rtui features (report-issue,
  flowchart, Zellij-style borders). Alignment is structure, not
  feature removal.

## Small-PR alignment steps, ordered

1. **Community files** (docs only): `SECURITY.md`,
   `.github/ISSUE_TEMPLATE/{bug,mod-api}.yml`, `dependabot.yml`.
   (`CONTRIBUTING.md` landed with this audit.)
2. **`api/herdr-rtui.d.ts`**: declare the mod API rtui actually
   implements, generated/checked against the loader; note per-symbol
   parity with `api/herdr.d.ts` (implemented / approximated /
   unsupported). Later: `api/released/` lock + CI compat check,
   mirroring upstream `just api-update` / `api-bless`.
3. **Mod entry filename**: accept `main.js` everywhere (already partly
   true), then rename shipped `mod.js` → `main.js` mod by mod with
   snapshot evidence. Keep `mod.js` as a fallback alias.
4. **`defaults/` layout**: move shipped `mods/` + `layouts/` under
   `defaults/` with `defaults/keys.json` (+ `keys.macos.json`) and
   `defaults/themes/*.json` extracted from built-in presets; keep
   root paths working for one release. Bigger move — own PR, gallery
   and release packaging updated together.
5. **Split `main.rs`** along upstream module lines where natural
   (`settings`/`keys` out of `config.rs` only if it stays simpler;
   otherwise keep `config.rs` and document why).
6. **Edition 2024 + toolchain pin** in CI (`RUST_TOOLCHAIN` env like
   upstream), `publish = false` on workspace packages that are not
   published to crates.io.
7. **Rename `ratatui-shell` → `herdr-shell`** only if upstream
   merge-back becomes real: it is the highest-churn, lowest-value
   rename today (imports, docs, gallery, skill). Until then, document
   the equivalence: ratatui-shell is rtui's herdr-shell.
8. **`justfile`** mirroring upstream task names (`check`, `test`,
   `api-update`) wrapping existing scripts, if contributors ask.

Each step: issue first, small PR, CI green, squash merge, how/why
comment before closing — same workflow as the rest of the repo.
