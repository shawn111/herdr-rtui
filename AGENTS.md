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
sh scripts/verify-real.sh               # anti-fake gate (below)
python3 scripts/self-review.py --build   # real run + nonsense checks
```

`scripts/verify-real.sh` is the hard gate; any FAIL blocks the PR:
no stub markers (`todo!`/`unimplemented!`/TODO/FIXME) in production
code outside the documented intentional stubs, `cargo test
--workspace`, `cargo test --no-default-features` (no-QuickJS path),
`HC_SOCKET=<missing> --check` exits nonzero and never passes on demo
data, `--snapshot --demo` renders labelled demo, and self-review.py.

### Critic pass (required before claiming done)

After the gate, review your own change like a hostile critic, and
put the result in the PR / how-why comment:

- **Evidence per claim.** Every claim ("fixed", "works", "live")
  names the command/output/screenshot/cast that proves it. A claim
  with no evidence is deleted or downgraded — never left standing.
- **UNVERIFIED list.** Anything not actually run is labelled
  `UNVERIFIED:` with why (no live hc here, other OS not run,
  browser not opened). Demo/mock/fake-hc proof never upgrades a
  live claim. Silence about a gap reads as a claim — list it.
- **Self-critique.** Name what could still be nonsense: the frame
  you didn't look at, the path the script doesn't exercise, the
  doc that may now be stale. Fix it, file it, or accept it in
  Limits with a reason.
- If the critic pass finds a gap the gate missed, the fix adds a
  gate/self-review check for it in the same PR.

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
- Borders: Zellij-style rounded panes by default, title in border, tight padding. Credit inspirations (herdr, Zellij, Ratatui, pairmux, Gemini — idea shaped with Gemini / Google AI Mode, and Gemini suggested the Critic → Evidence → Fix self-review / verify-real loop) in README.

## Releases (dev musl vs full, issue #94)

- **Dev (default): Linux musl only, auto-built.** Push/PR CI
  (`test`, `snapshot`) builds/tests the x86_64 musl target only;
  all functions/code stay in tree. Every push to `main` (merged
  PR) auto-runs `release` as a dev build: musl tarballs only
  (x86_64 for wget testing + aarch64, which the unkernel try
  page runs via Pages — try tracks dev, not formal latest),
  version-stamped `<next-patch>-pr<PR>-<MMDDHHMM>` (Asia/Taipei,
  e.g. last release `0.2.7` in `Cargo.toml` -> dev
  `0.2.8-pr111-12122229`; semver: `0.2.7-pr...` would sort
  before released `0.2.7`, `0.2.8-pr...` sorts after it and
  before `0.2.8`. PR from the squash-merge
  subject, `pr0` when none, `pr_number` input overrides on
  manual runs), published to the rolling **`dev`
  prerelease** (fixed tag + asset name, replaced each merge,
  `scripts/publish-dev-release.sh`) so anyone can download it
  without a GitHub login — Actions artifacts 404 for `wget`:
  `wget https://github.com/shawn111/herdr-rtui/releases/download/dev/herdr-rtui-dev-x86_64-unknown-linux-musl.tar.gz`
  It is a prerelease, never "Latest", and npm is untouched, so
  "latest" never moves on a dev build. Manual `release` run
  `full=false` rebuilds/republishes one on demand. Never build
  all platforms for dev.
- **Full (human-ready only):** rebuild all platforms only when a
  human says ready — manual `test` run with `full=true` for the
  macOS/Windows/Android matrix, then manual `release` run with
  `full=true` + tag (or push a `v*` tag) for the multi-platform
  GitHub Release. Release only after the gate for that version
  passes (real-hc verification, full CI green, snapshot + Pages).
- **npm publish is manual + human-ready only** (`npm-publish`
  workflow_dispatch); a GitHub Release never auto-publishes npm.
  Run it by hand after the full release assets are verified.
- Update `CHANGELOG.md`, verify every asset + `SHA256SUMS.txt`
  on the release page. `Cargo.toml` / npm / status lines hold
  the last *released* version (dev stamps its next patch, see
  above) — sync them to the new release after it ships, so dev
  rolls to the following patch; do not bump them ahead of the
  formal tag or dev would skip a patch.
