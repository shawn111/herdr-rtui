# AGENTS.md — herdr-rtui

Guidance for coding agents working in this repo.

## Workflow (required)

- Every change needs an **issue first, then a PR**. No direct push to `main`.
- Branch from `main`, open a PR referencing the issue (`refs #N`), merge only after CI is green.
- **Squash merge**: one PR = one commit on `main`, for tracing.
- Keep each PR **small and meaningful**: one purpose, clear title and body (why + evidence), no bundling unrelated changes into a large PR. Split big work into sequential small PRs.
- Every issue/PR includes an **asciinema cast** in its how/why comment as evidence: CI (snapshot workflow, runs on PRs) uploads the `herdr-rtui-cast` artifact — link that run/artifact in the PR body, or upload the cast to asciinema.org and link it. Locally: `python3 scripts/record-cast.py` records the demo TUI (100x30, scripted Tab/Enter/Esc/q, demo data only) to `herdr-rtui.cast`; do not commit the cast file. When recording/reviewing the cast, if you find a new issue, file a GitHub issue for it (cast link + timestamp) instead of ignoring it.
- Before closing an issue, comment **how and why** it was done, with evidence (tests, CI runs, snapshots). Do not close by commit message alone.
- Batch related files into one PR; keep PRs reviewable.

## Self-review (required, every PR)

Demo-good is not good. Before opening a PR and before any release, run
the real binary and look at it like a user — see `docs/self-review.md`:

```sh
python3 scripts/self-review.py --build   # real run + nonsense checks
```

- Every `FAIL` blocks the PR. Every `WARN` is fixed, filed as its own
  issue, or explicitly accepted in the PR's Limits — never silently
  ignored.
- Open the snapshots/screenshot the script writes; check the default
  frame makes sense (main pane biggest, nothing blank/cut/mislabelled,
  demo always labelled demo, real means real hc + real shell).
- If a human finds nonsense the script missed, the fix PR adds a
  script check for it.
- PR evidence includes the self-review counts, snapshot/screenshot,
  and cast link. Issues get how/why + `ready-to-review`; a human
  verifies and closes — never self-close.

## Build / test / verify

```sh
cargo build --workspace
cargo test --workspace
cargo test --workspace --no-default-features   # JSON-mod path, no C compiler
cargo run -p herdr-rtui -- --check --demo
cargo run -p herdr-rtui -- --snapshot --demo
cargo run -p herdr-rtui -- --help    # grouped help
cargo run -p herdr-rtui -- --skill   # agent skill text (skills/herdr-rtui/SKILL.md)
```

- Every mod in `mods/` must pass `--check --demo` and `--snapshot --demo`; CI snapshots every mod. New mods need a gallery card + preview (`scripts/gallery-previews.py`).
- Verify against a real `hc` before claiming live behavior; demo/mock proof is not enough for a release. `scripts/test-real-hc.sh` is the check. Prefer the upstream `hc` binary.
- State limits honestly (e.g. Windows live-hc is demo-only, prebuilt Termux archive is the no-QuickJS build, PTY pane is read-polling + line send, not raw attach).

## Conventions

- Config follows the herdr pattern: `~/.config/herdr-app` (and rtui home layered above), `settings.json` / `keys.json` snake_case keys, `themes/`, `layouts/`, `mods/<name>/main.js` + `mod.json`. rtui-only keys are marked **(rtui extension)** in the user guide.
- User-configurable where possible (e.g. `border_style`, `padding`); CLI flags mirror settings keys in kebab-case.
- Converter/report tools must list what is **not supported** with line numbers; nothing silently dropped.
- Keep public writing generic: no private, company, or machine-specific details in README, docs, commits, issues, or release notes. Say "headless / no-GPU machines".
- Borders: Zellij-style rounded panes by default, title in border, tight padding. Credit inspirations (herdr, Zellij, Ratatui) in README.

## Releases (dev musl vs full, issue #94)

- **Dev (default): Linux musl only, auto-built.** Push/PR CI
  (`test`, `snapshot`) builds/tests the x86_64 musl target only;
  all functions/code stay in tree. Every push to `main` (merged
  PR) auto-runs `release` as a dev build: musl tarball only,
  version-stamped `<base>-<MMDDHHMM>` (Asia/Taipei, e.g.
  `0.2.7-12121607`), uploaded as workflow artifact
  `herdr-rtui-<version>-musl-dev` (14-day retention) to download
  and test — no GitHub Release, no npm, so "latest" never moves
  on a dev build. Manual `release` run `full=false` rebuilds one
  on demand. Never build all platforms for dev.
- **Full (human-ready only):** rebuild all platforms only when a
  human says ready — manual `test` run with `full=true` for the
  macOS/Windows/Android matrix, then manual `release` run with
  `full=true` + tag (or push a `v*` tag) for the multi-platform
  GitHub Release. Release only after the gate for that version
  passes (real-hc verification, full CI green, snapshot + Pages).
- **npm publish is manual + human-ready only** (`npm-publish`
  workflow_dispatch); a GitHub Release never auto-publishes npm.
  Run it by hand after the full release assets are verified.
- Update `CHANGELOG.md`, bump the workspace version, verify every
  asset + `SHA256SUMS.txt` on the release page.
