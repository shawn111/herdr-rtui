# Closed-issue review — really fixed?

> **Superseded — historical snapshot, do not cite as current.**
> This audit is the v0.2.1 state on 2026-12-12 (38 closed:
> 24 FIXED / 14 PARTIAL). It was superseded the same day by the
> stricter re-audit in [review-fix-plan.md](review-fix-plan.md)
> (#73: 39 closed, 10 GOOD / 26 PARTIAL / 3 BAD), then by
> [all-issues-review.md](all-issues-review.md) (v0.2.6, 56
> issues) and the real-run test steps in
> [issue-test-steps.md](issue-test-steps.md) (28 PASS /
> 26 PARTIAL / 2 FAIL). Several verdicts below are now stale —
> e.g. npm **is** published (#25/#37, guide/README updated),
> tabs are real and switchable (#97, not labels), and the
> gallery strip renders a summary (#13/#70). Read this file
> only as the record of what was true at v0.2.1; current
> verdicts live in the three docs above.

Audit for issue #54, 2026-12-12. Local checkout v0.2.1, re-verified
today, not copied from old how/why comments. Closed issues #1–#47
(38 closed; #26/#27/#29/#39–#42/#46/#48/#50/#52 are PRs, #43/#49/#51
open ready-to-review).

## Evidence run today

- `cargo test --workspace`: **105 passed** (8+44+53), 0 failed.
- All **24 runnable mods** `--snapshot --demo --no-config --mod <file>`
  exit 0 (25 mod dirs incl. converter fixture; gallery says Mods (25),
  25 preview PNGs).
- `--version` = herdr-rtui 0.2.1; `--help`, `--skill`, `--changelog` OK.
- `--check --no-config` exit 0, labelled demo + socket candidates +
  next steps; `--check --config config.example.json` exit 0;
  bad theme config exit 1; `--check|head` and `--snapshot|head` exit 0
  (no broken-pipe panic).
- `--report-issue --no-config` exit 0, diagnostics, home redacted.
- convert-mod on sample with `.hover()/.run()`: report lists
  Not supported with line numbers, exit 2, TODO in output.
- Live 200: project page, gallery, 繁體中文 page
  (shawn111.github.io/herdr-rtui[/gallery.html|/index.zh-TW.html]).
- Release v0.2.1 assets: Linux gnu+musl, macOS arm64+x86_64,
  Windows zip, Android/Termux, SHA256SUMS.txt (7 assets).
- npm registry `herdr-rtui`: **404 — not published**.
- Cast re-recorded `scripts/record-cast.py` (100x30, Tab/Enter/Esc/q,
  28,002 bytes, demo only) and reviewed: tab bar, demo label, pane
  focus visible; no new bug spotted in cast. Note: no live `hc` on
  this machine today, so live-hc items below are code/test evidence,
  not a fresh live run.

## Verdicts

| # | Issue | Verdict | Evidence today | Limit |
|---|---|---|---|---|
| 1 | Import syntax | FIXED | example-imports snapshot; tests | — |
| 2 | Live PTY pane | PARTIAL | pty_pane snapshot; terminal.read/send code | Polling + line send, **no raw `terminal.attach`/VT emulator** |
| 3 | Test real hc | PARTIAL | scripts/test-real-hc.sh exists; prior hc 0.1.23 run | **Not re-run today** (no hc here) |
| 4 | Async mods | FIXED | example-async snapshot; timer tests | No async host APIs/fetch |
| 5 | gpui-shell compat | PARTIAL | example-compat snapshot; compat-test-report.md | Subset only; overlays/hover/run etc. approximated/unsupported |
| 6 | events.subscribe | PARTIAL | hc.rs subscribe code + tests | Not live-verified today; full re-snapshot |
| 7 | Converter | FIXED | Ran today: unsupported listed, exit 2 | Line-based; unknown methods may flag |
| 8 | herdr-app config | PARTIAL | --check config summary; example loads | Many keys recognized-not-applied; layout structure not applied |
| 9 | Legacy hotkeys | FIXED | legacy-hotkeys snapshot; prefix in --check | Some actions unsupported (listed) |
| 10 | Windows/macOS builds | PARTIAL | v0.2.1 macOS+Windows assets exist | **Windows live hc demo-only**; unsigned; no manual Mac/Win run |
| 11 | Guide + skill | FIXED | docs/user-guide.md; --help/--skill run | — |
| 12 | Mouse select/copy | FIXED | OSC52 code + tests | Terminal must support OSC52; Shift+drag fallback |
| 13 | Gallery page | PARTIAL | Gallery live 200, Mods (25), 25 PNGs | Preview freshness vs latest frame not pixel-verified |
| 14 | Changelog viewer | FIXED | --changelog + changelog mod snapshot | No scrolling long content |
| 15 | Layout presets | PARTIAL | 6 layouts/*.json + layout mods snapshot | **Layout structure not applied by host**; mod is the layout |
| 16 | Files/git diff | FIXED | files-diff snapshot; path-guard tests | Unstaged diff only; no scrolling |
| 17 | Flowchart mod | FIXED | example-flowchart snapshot | — |
| 18 | Zellij borders | FIXED | Snapshot rounded connected frame; config keys | — |
| 19 | Termux | PARTIAL | Android asset in v0.2.1; install script | **Prebuilt is no-QuickJS JSON-mod build**; full JS needs native build |
| 20 | AGENTS.md | FIXED | AGENTS.md present, cast+ready-to-review rules | — |
| 21 | Zellij layout beauty | PARTIAL | Snapshot tab/status bars, connected frames | **Tabs are labels, not switchable workspaces** |
| 22 | Mouse resize | FIXED | Resize/persist code + tests; Shawn confirmed resize | — |
| 23 | Docs step-by-step | FIXED | docs/issue-steps.md (434 lines), guide feature index | — |
| 24 | macOS cross-compile | FIXED | v0.2.1 x86_64-apple-darwin asset present | Cross leg not native-tested |
| 25 | npm package | PARTIAL | npm/ package + publish workflow exist | **Not published (registry 404)**; install command fails today |
| 28 | Squash/small PR workflow | FIXED | AGENTS/CONTRIBUTING rules; PR history squash | Repo settings not API-verifiable unauthenticated |
| 30 | Demo/no pane switch | FIXED | --check demo reason; Tab/Enter/Esc in cast+tests | Shawn has not yet verified on his machine with v0.2.1 |
| 31 | README page links | FIXED | README top links; pages live 200 | — |
| 32 | Review all functions | FIXED | docs/function-review.md; bugs #34–#37 filed | Review itself found partials above |
| 33 | Auto-launch hc | PARTIAL | Code+fake-hc tests; --check explains it | **Not live-verified with real hc today** |
| 34 | config.example fails | FIXED | Ran today exit 0 | — |
| 35 | Broken-pipe panic | FIXED | Ran today pipe exit 0 both | — |
| 36 | Config errors exit 0 | FIXED | Bad config exit 1 today | — |
| 37 | Docs npm not published | PARTIAL | Guide says coming soon | **README still heads “Install via npm (easiest)”** — contradicts |
| 38 | Report-issue mod/CLI | FIXED | --report-issue ran; mod snapshot; real #43 | Button/layout is #49 (ready-to-review) |
| 44 | Asciinema each PR | PARTIAL | snapshot.yml cast artifact; cast re-recorded | **Not added to all older issues** (Shawn caught this) |
| 45 | Align herdr-app structure | PARTIAL | docs/upstream-alignment.md + CONTRIBUTING | Alignment steps are follow-ups, not done (api/*.d.ts etc.) |
| 47 | EN/繁體中文 README+page | FIXED | README.zh-TW.md; zh page live 200 | Ongoing sync needed |

## Summary

- **38 closed: 24 FIXED, 14 PARTIAL, 0 NOT fixed.**
- Shawn is right to doubt: several were closed on code/CI evidence
  while the user-visible end state is incomplete — npm unpublished
  (#25/#37), Windows/Termux limits (#10/#19), PTY not raw (#2),
  layout/tab structure (#15/#21), alignment follow-ups (#45),
  cast missing on older issues (#44), live-hc not re-verified
  (#3/#6/#33).
- Recommendation: reopen or file follow-ups for #25/#37 (publish +
  README wording), #44 (cast on every issue), #45 steps; keep
  partials labelled in docs; human verifies v0.2.1 first-run
  (auto-launch + click focus) before closing #51/#49/#43.
