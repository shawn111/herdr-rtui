# Review + fix plan — demo-good but buggy

Issue #73, 2026-12-12. Shawn: "good for demo but still quite buggy,
make a review and fix plan", then: "even closed issues might not
good". Audit of open issues, **all 39 closed issues re-audited
against current code/tests/live state**, and first-run / input /
mouse / resize / hc / machines / mods / npm / try. v0.2.5 shipped
during this audit (release + npm 0.2.5, PR #72); main.rs/config.rs
not touched here.

## Status update (2026-12-12, v0.2.7) — read this first

The audit below is the v0.2.5 snapshot. Since then:

- **3 BAD fixed:** #37/#47 npm docs now say published in guide,
  README, and zh page; #13 one-line strip shows a summary
  (24/24 mods non-blank in all-issues-review.md) and gallery
  previews regenerated (25/25). User-guide mismatches found by
  the later #88 audit (clamp, `{`/`}`, duplicated rows, stale
  counts, missing `layouts/main.json`, ignored key examples)
  are fixed in docs/user-guide.md.
- **P0 partially landed:** self-review + `scripts/verify-real.sh`
  gate exist (#92, docs/self-review.md) and AGENTS.md carries
  the ready-to-review / human-closes rule; real tabs (#97) and
  new panes/splits (#78) shipped, so "#21 tabs are labels" is
  stale. Converter evidence expanded to 160 mods (#77,
  docs/convert-recipe.md + skills/convert-mod/SKILL.md).
- **Still open from P0:** live-hc smoke in CI (no workflow runs
  `scripts/test-real-hc.sh` or `verify-real.sh` yet — both are
  local/manual gates), first-run matrix in CI, truncation/
  ellipsis sweep, and the human verify-and-close sweep of the
  ready-to-review backlog. Cast-per-issue (#44) is still not
  complete for older issues.
- **Current verdicts:** docs/all-issues-review.md (v0.2.6) and
  docs/issue-test-steps.md (real run, 28 PASS / 26 PARTIAL /
  2 FAIL: #71 machines, #75 mod install) supersede the counts
  below. Definition of done for #73 is unchanged and not yet
  met: P0 items 2–5 + human verification remain.

## Evidence today

- `cargo test --workspace`: **110 passed** (8+49+53), 0 failed.
- All **24 runnable mods** `--snapshot --demo --no-config` exit 0.
- Default snapshot (100x30): one-line mod strip, terminal pane
  largest, input `> type command, Enter send` under output.
  Visible defects in that snapshot: sidebar rows truncate
  (`t1 claude working (`, `t2 codex blocked (d`) and the mod
  strip line truncates mid-sentence — no ellipsis, text just cut.
- `--check --no-config`: v0.2.5, demo reason + socket candidates +
  next steps; auto-launch enabled, hc binary not found here.
- npm latest **0.2.5** = latest release (8 assets incl. macOS
  arm64+x86_64, Windows, Termux, aarch64-musl); Pages project /
  gallery / zh / try all HTTP 200, gallery 25/25 previews live.
- No live `hc` on this machine: live items are code/fake-hc
  evidence, not a fresh real-terminal run. Shawn verified hc
  connect + pane select + #60 selection on his machine (v0.2.2–24).

## Closed-issue re-audit — Shawn is right (39 closed)

Stricter bar than #54: **GOOD** = user-visible end state verified
today; **PARTIAL** = works with a material limit, stale docs, or
no live verification; **BAD** = closed claim false/misleading or
broken by default today. #54 said 24 fixed / 14 partial / 0 bad
(of 38). Re-audit today: **10 GOOD / 26 PARTIAL / 3 BAD (of 39,
incl. #60)**. The drop is mostly the stricter bar + live bugs
found after closure + two new defects below — not 14 regressions,
but "closed" clearly did not mean "good".

### BAD — reopen candidates

| # | Why bad today | Evidence | Action |
|---|---|---|---|
| #37 | Docs say npm not published; npm 0.2.5 is live | user-guide.md:97 "coming soon — not yet published… will not work today" while EN README leads "Install via npm (easiest)" | **Reopen** (or expand #66 to name user-guide + zh files) |
| #47 | EN/zh sync claim false | README.zh-TW npm section self-contradictory ("尚未發布…但目前已在 npm 上"), zh page says not published, READMEs stale v0.2.3 | **Reopen**, fold zh fix into #37/#66 |
| #13 | Gallery previews don't preview | #70 one-line strip renders **blank for 22/24 mods** (only example + legacy-hotkeys show); regenerated preview PNGs show empty mod pane; mods render fine at `main_split:50` | **Reopen or new P0** "strip shows first content line", regenerate previews, blank-preview CI check |

Also near-bad: **#44 cast-per-PR** — CI cast artifacts exist, but
only 1/39 closed issues and 0/11 PRs after #46 carry a public
asciinema link; artifacts expire (~90 days). Reopen or file
enforcement follow-up; scripted Tab/Enter/Esc/q cast exercises no
mouse/input/resize, which is how #57–#68 shipped unseen.

### GOOD (10) — verified today, keep closed

#1 imports, #4 async, #7 converter (ran: unsupported listed,
exit 2), #9 legacy hotkeys (22 bindings), #12 mouse select/copy,
#18 Zellij borders, #34 config.example exit 0, #35 pipe exit 0,
#36 bad config exit 1, #60 selection clamp (Shawn-verified).
Evidence: 110 tests, 24/24 mod snapshots, CLI checks run today.

### PARTIAL (26) — keep closed only with open follow-up / stated limit

- **Live-unverified:** #2 PTY polling not raw attach, #3 real hc
  not re-run (no hc here, no live-hc CI), #6 events, #33
  auto-launch. Shawn connected on his machine; CI never has.
- **Subset/structure:** #5 compat (261 not-supported in report),
  #8 config recognized-not-applied + layout structure, #15 layout
  presets blank at default strip + structure not host-applied,
  #21 tabs are labels + truncation, #45 alignment steps 1–8 undone
  (no api/*.d.ts).
- **Platform limits:** #10 Windows live demo-only/unsigned, #19
  Termux prebuilt no-QuickJS, #24 Intel-mac cross leg never run
  in CI (asset present every release).
- **Blank-at-default-strip (#70 side-effect):** #14 changelog,
  #15 layouts, #16 files-diff, #17 flowchart, #38 report-issue
  (button invisible until strip expanded; CLI fine). One strip
  fix un-partials all five + #13.
- **Docs stale:** #11 guide "Current release v0.2.0", #23 steps
  stop at #19 + mod counts 23/24/25 disagree, #31 README status
  v0.2.3, #32 function-review is v0.2.0 audit that missed
  #55–#70.
- **Process:** #20 AGENTS.md lacks ready-to-review/human-closes
  rule, #22 resize (later #57), #25 npm (later #55/#62, trusted
  publishing pending), #28 squash (settings not publicly
  verifiable; commit pattern consistent), #30 focus (later
  #58/#59/#68), #44 cast links (above).

Rule from now: a PARTIAL closed issue must point at an open
follow-up or an accepted limit in docs; never cite it as done.

## Open issues (15)

| # | Issue | State |
|---|---|---|
| 73 | This review+fix plan | open |
| 71 | Machine actions: selectable, exec/run-on, herd invite | open, not started |
| 70 | Mod panel one line | shipped v0.2.5; blank-strip defect above |
| 68 | Input wrong pane | fixed v0.2.4, awaiting Shawn verify |
| 66 | Docs try link / status / npx first | try link+status done PR #67; npx-first remains |
| 63 | Try in webpage (unkernel) | live, verified boot; ready-to-review pending |
| 62 | npm mod path | fixed v0.2.3, ready-to-review |
| 59 | Mouse switch focus | fixed v0.2.2, ready-to-review |
| 58 | Input inside pane | fixed v0.2.2/23, ready-to-review |
| 57 | Resize one direction | fixed v0.2.2, ready-to-review |
| 55 | npm install-scripts | fixed v0.2.2 lazy download, ready-to-review |
| 54 | Closed-issue review | doc done, 14 partials below |
| 51 | Release v0.2.1 before npm | done (npm 0.2.1→0.2.4), ready-to-review |
| 49 | Report layout+button | done, ready-to-review |
| 43 | Report-issue e2e test | ready-to-review, Shawn to close |

Closed partials still real (from #54): #2 PTY polling not raw
attach, #3/#6/#33 live hc not re-verified in CI, #5 compat subset,
#8 config recognized-not-applied + layout structure, #10 Windows
live demo-only/unsigned, #13 gallery preview freshness, #15 layout
structure, #19 Termux no-QuickJS prebuilt, #21 tabs are labels,
#44 cast not on older issues, #45 alignment steps. Fixed since
#54: #25/#37 npm published, README status/try link (#66/#67).

## Root causes (why demo-good, live-buggy)

1. **Verification gap**: CI/tests are demo + fake-hc. Every live
   bug Shawn found (demo/no-focus, resize one-way, input wrong
   pane, selection over pane, npm mod path) was invisible to CI.
2. **Two-pane ambiguity**: mod pane and host terminal both looked
   like terminals (#68); layout defaults churned 65→35→one-line
   in three releases, saved settings migrating each time.
3. **Truncation without ellipsis** in sidebar/mod strip makes
   state unreadable at default sizes.
4. **Release cadence**: 0.2.1→0.2.5 in one day, each fixing the
   previous first-run; ready-to-review backlog (8 labelled;
   #51/#63/#66/#68/#70 open unlabelled) grows
   faster than human verification.

## Fix plan — small PR sequence

Workflow per PR: issue first, branch, CI, cast recorded+reviewed
(fire issue if cast shows bug), screenshot preview, squash,
how/why + `ready-to-review`, Shawn verifies + closes.

### P0 — closed-issue re-verification sweep (before any feature)

**Feature freeze until P0 exits.** New features (#71 machines,
raw attach) wait; fixing BAD/partial closed issues is the work.

0. **Fix the 3 BAD first**: strip shows mod's first content line
   + regenerate gallery previews + blank-preview CI check (#13);
   npm docs truth in user-guide + zh README/page (#37/#47, via
   reopen or expanded #66); cast link required in PR body +
   how/why, cast script gains click/type/resize/selection (#44).
1. **Re-verify every closed issue in batches**, user steps from
   docs/issue-steps.md, on live hc + clean first-run, screenshot
   + cast each, Shawn sign-off per batch; any failure reopens
   that issue (not a new vague bug):
   A. input/mouse/layout: #2 #12 #18 #21 #22 #30 #33 #60
   B. install/docs: #10 #11 #13 #19 #23 #24 #25 #31 #37 #47
   C. mods/config: #1 #4 #5 #7 #8 #9 #14 #15 #16 #17 #38
   D. process/live: #3 #6 #20 #28 #32 #44 #45 (incl. adding the
      ready-to-review rule to AGENTS.md, #20)
   Exit: BAD = 0, every PARTIAL has open follow-up or accepted
   limit in docs, ready-to-review < 3.
2. **Live-hc smoke in CI** (#3/#6/#33): download upstream hc in
   snapshot workflow, run scripts/test-real-hc.sh + PTY script
   (click sidebar→type→Enter→output, Tab/Esc, resize both ways,
   selection clamp). Acceptance: CI job green with real hc;
   cast artifact from live run. Risk: hc asset/URL changes —
   pin version + SHA.
3. **First-run matrix test**: clean HOME + temp cwd, three entry
   points (`npx herdr-rtui`, release tarball, `cargo run`):
   auto-launch or labelled demo, mod loads, input visible.
   Acceptance: scripted, in CI; screenshot each.
4. **Truncation/ellipsis + sidebar width**: ellipsis on cut
   labels, status word kept (`t1 claude ●`), mod strip wraps or
   ellipsizes. Acceptance: snapshot at 80x24/100x30/160x50,
   no mid-word cut without `…`.
5. **Verify-and-close sweep** (open ready-to-review): Shawn runs
   current release, closes or reopens #43/#49/#54/#55/#57/#58/
   #59/#62 + unlabelled #51/#63/#66/#68/#70, one checklist
   comment each.

### P1 — core function gaps

6. **Machine actions #71**: verify real `machine.list` shape on
   live hc first, then selectable machines, run-on/exec binding,
   invite create/list/cancel. Acceptance: fake-hc + live cast.
7. **PTY raw attach #2**: `terminal.attach` framed stream + VT
   emulator, fallback to polling. Biggest item; split: protocol
   probe PR, emulator PR, input-raw PR. Acceptance: vim/htop
   cast, resize SIGWINCH.
8. **Layout structure #15/#8/#21**: apply layouts/*.json host-side
   or document mod-is-layout honestly; tabs switchable or remove
   tab labels. Acceptance: layout preset changes panes in cast.
9. **Config applied audit #8**: every recognized key either
   applied or listed not-applied in --check. Acceptance: table
   in user guide generated from code.
10. **npm/try hardening**: npx-first docs (#66 remainder),
   trusted publishing before token expiry 2027-03-12, try page
   version stamp + fallback message test. Acceptance: fresh
   Cloud-Shell-style install script in CI (install-scripts off).

### P2 — polish / upstream

11. Windows live transport (#10) + signing; Termux QuickJS
    bindings (#19); gallery preview freshness CI diff (#13);
    cast links on older issues (#44); alignment steps (#45:
    api/*.d.ts first); compat subset expansion (#5) by gallery
    mod demand; scrolling in changelog/files-diff (#14/#16).

## Risks

- Saved-settings migration each layout change (#70 pattern):
  version-stamp settings, test upgrade from 0.2.1–0.2.4 fixtures; strip-content fix must not
  re-break saved `main_split` values.
- Live-hc CI flakiness: socket timing — retry + timeout, mark
  job required only after 1 week green.
- Raw attach VT emulator scope creep: timebox, polling fallback
  stays default until cast proves vim/htop.
- Token expiry / bypass-2FA restriction Jan 2027: trusted
  publishing is P1, not P2, if release cadence stays daily.
- Privacy: casts/screenshots demo data only, generic wording.

## Definition of done for #73

P0 items 0–5 merged + Shawn-verified, BAD closed issues = 0; P1 items filed as separate
issues with acceptance tests; this doc linked from #73 how/why,
`ready-to-review`, not closed by agent.
