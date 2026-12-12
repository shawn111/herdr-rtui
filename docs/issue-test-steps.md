# Issue test steps — real-run review (v0.2.6)

2026-12-12. Shawn: "real run with snapshot and checking, write the test steps." Actually ran: `cargo test --workspace`, every mod `--snapshot`, CLI flags, PTY mouse/keys/typing, live isolated `hc` (auto-launch, send/read, 2nd terminal), live OpenCode 1.19.6 agent terminal + prompt, mod-install copy test, converter, config/pipe checks, cast script, Pages/gallery/try/zh fetch, npm registry + real `npx`, release assets. Evidence under `assets/issue-review/` (snapshot .txt per mod/CLI/live, PNG renders, cast). PR numbers (#26/#27/#29/#39-42/#46/#48/#50/#52/#53/#56/#61/#64/#65/#67/#69/#72/#76) are not issues and are excluded; 56 issues #1-75 listed.

## Result: 28 PASS · 26 PARTIAL · 2 FAIL (56 issues)

- cargo test: rc=0 test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s; test result: ok. 49 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.53s; test result: ok. 53 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.61s; test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s (`assets/issue-review/cargo-test.txt`)
- mods: 25/25 mods; strip nonblank 25/25
- FAIL: #71 machine actions missing; #75 mod.js install never default + no install command.
- Notable PARTIAL: #74 OpenCode read OK this run (no EAGAIN) but agent status not surfaced; #6 events still 'connecting…' in snapshot; #21 truncation; #49 button not clicked this run; #63 unkernel boot not re-run (page 200 only); #10/#19/#24 platform assets ship but not run here.

## Per-issue test steps

| # | Issue | Verdict | Test steps | Command | Expected | Actual | Evidence |
|---|---|---|---|---|---|---|---|
| 1 | ES imports | **PASS** | Snapshot imports mod expanded | `--snapshot --demo --config cfg50 --mod mods/example-imports/mod.js` | renders, rc0 | rc=0 | `assets/issue-review/modx-example-imports.txt` |
| 2 | PTY pane | **PARTIAL** | Live hc terminal, snapshot output, type in PTY | `live hc + --snapshot; PTY Enter/type/Enter` | output+input in pane; raw attach n/a | live output rc=0; typing status=0 len=18625; no raw terminal.attach/VT (known limit) | `assets/issue-review/live-snapshot2.txt` |
| 3 | Real hc | **PASS** | Isolated hc, --check/--snapshot/send/read | `hc run shell; rtui --check/--snapshot` | hc connected, marker round-trip | rc=0; rc=0 | `assets/issue-review/live-check.txt` |
| 4 | Async mods | **PASS** | Snapshot example-async expanded | `--snapshot --mod mods/example-async/mod.js` | timers render rc0 | rc=0 | `assets/issue-review/modx-example-async.txt` |
| 5 | Compat adapter | **PARTIAL** | Snapshot example-compat; read compat report | `--snapshot --mod mods/example-compat/mod.js` | compat subset renders; unsupported listed | rc=0; subset per docs/compat-test-report.md | `assets/issue-review/modx-example-compat.txt` |
| 6 | events.subscribe | **PARTIAL** | Live hc, add 2nd terminal, snapshot | `hc run --bg second; rtui --snapshot` | new terminal appears; events live | rc=0; status bar still 'events: connecting…' in snapshot | `assets/issue-review/live-snapshot3.txt` |
| 7 | Converter | **PASS** | Run convert-mod on fixture | `convert-mod mods/example-convert/input.js` | unsupported listed w/ lines | rc=2 | `assets/issue-review/converter.txt` |
| 8 | herdr-like config | **PARTIAL** | --check with config.example + bad config | `--check --config config.example.json` | applied/recognized/unknown reported | example rc=0; recognized-not-applied keys remain (known) | `assets/issue-review/config-example.txt` |
| 9 | Legacy hotkeys | **PASS** | Snapshot legacy-hotkeys expanded | `--snapshot --mod mods/legacy-hotkeys/mod.js` | bindings render rc0 | rc=0 | `assets/issue-review/modx-legacy-hotkeys.txt` |
| 10 | Windows/macOS builds | **PARTIAL** | Check latest release assets (cannot run Win/Mac here) | `GitHub API releases/latest` | assets for all platforms | tag=v0.2.6 assets=8 ['herdr-rtui-v0.2.6-aarch64-apple-darwin.tar.gz', 'herdr-rtui-v0.2.6-aarch64-linux-android.tar.gz', 'herdr-rtui-v0.2.6-aarch64-unknown-linux-musl.tar.gz', 'herdr-rtui-v0.2.6-x86_64-apple-darwin.tar.gz', 'herdr-rtui-v0.2.6-x86_64-pc-windows-msvc.zip', 'herdr-rtui-v0.2.6-x86_64-unknown-linux-gnu.tar.gz', 'herdr-rtui-v0.2.6-x86_64-unknown-linux-musl.tar.gz', 'SHA256SUMS.txt'] ; Windows live-hc demo-only, unsigned, no manual run | `assets/issue-review/release-latest.json` |
| 11 | User guide + --skill | **PASS** | Run --help/--skill, check guide npm text | `--help; --skill; grep docs` | grouped help, skill, current guide | help rc=0 len=4778; skill rc=0 len=10214; stale-npm hits=[] | `assets/issue-review/cli-help.txt` |
| 12 | Mouse select+copy | **PASS** | PTY SGR drag in pane, look for OSC52 | `PTY drag (30,15)->(70,18)` | OSC52 copy on release | osc52=True | `assets/issue-review/pty-drag-copy.txt` |
| 13 | Gallery page | **PASS** | Snapshot all mods (strip), fetch gallery | `--snapshot each mod; GET gallery.html` | all mods render, strip non-blank, gallery 200 | 25/25 mods; strip nonblank 25/25; HTTP 200 len=12368 | `assets/issue-review/mods-summary.txt` |
| 14 | Changelog viewer | **PASS** | --changelog + snapshot changelog mod | `--changelog; --snapshot --mod mods/changelog/mod.js` | changelog text renders | rc=0 len=15245; rc=0 | `assets/issue-review/cli-changelog.txt` |
| 15 | Layout presets | **PARTIAL** | Snapshot 6 layout mods expanded, check layouts/*.json | `--snapshot --mod mods/layout-*/mod.js` | 6 presets render; structure host-applied? | all 6 rc0; json layouts/*.json present; layout structure still not host-applied | `assets/issue-review/modx-layout-herdr.txt` |
| 16 | Files + git diff | **PARTIAL** | Snapshot files-diff expanded | `--snapshot --mod mods/files-diff/mod.js` | files/diff render | rc=0 ; no scroll, unstaged only | `assets/issue-review/modx-files-diff.txt` |
| 17 | Flowchart mod | **PASS** | Snapshot example-flowchart expanded | `--snapshot --mod mods/example-flowchart/mod.js` | nodes render rc0 | rc=0 | `assets/issue-review/modx-example-flowchart.txt` |
| 18 | Zellij borders | **PASS** | Snapshot all 5 border styles | `--snapshot --border-style rounded\|plain\|heavy\|double\|none` | each renders rc0 | rounded:rc=0, plain:rc=0, heavy:rc=0, double:rc=0, none:rc=0 | `assets/issue-review/border-rounded.txt` |
| 19 | Termux | **PARTIAL** | Check release asset + install script (no Android here) | `GitHub API assets; scripts/install-termux.sh` | Termux asset ships | tag=v0.2.6 assets=8 ['herdr-rtui-v0.2.6-aarch64-apple-darwin.tar.gz', 'herdr-rtui-v0.2.6-aarch64-linux-android.tar.gz', 'herdr-rtui-v0.2.6-aarch64-unknown-linux-musl.tar.gz', 'herdr-rtui-v0.2.6-x86_64-apple-darwin.tar.gz', 'herdr-rtui-v0.2.6-x86_64-pc-windows-msvc.zip', 'herdr-rtui-v0.2.6-x86_64-unknown-linux-gnu.tar.gz', 'herdr-rtui-v0.2.6-x86_64-unknown-linux-musl.tar.gz', 'SHA256SUMS.txt'] ; prebuilt no-QuickJS (known) | `assets/issue-review/release-latest.json` |
| 20 | AGENTS.md | **PARTIAL** | Read AGENTS.md, grep ready-to-review | `grep ready-to-review AGENTS.md` | workflow rules incl ready-to-review | AGENTS.md exists; ready-to-review rule: False | `AGENTS.md` |
| 21 | Zellij layout beauty | **PARTIAL** | Demo snapshot: tab/status bar, frames, truncation | `--snapshot --demo --no-config` | connected frames, bars, no mid-word truncation | rc=0 len=3029; tabs are labels, sidebar text truncates (t3 opencode-agent l…) | `assets/issue-review/cli-snapshot_demo.txt` |
| 22 | Mouse resize | **PARTIAL** | PTY drag sidebar separator both ways | `PTY SGR drag x23->35->18` | pane resizes both directions | len=16101 (frame changed; width not asserted) | `assets/issue-review/pty-resize-mouse.txt` |
| 23 | Step-by-step docs | **PARTIAL** | Check docs/issue-steps.md coverage | `grep issue-steps.md` | steps for every issue | steps stop at #19; this doc now covers #1-75 | `docs/issue-steps.md` |
| 24 | Intel-mac cross-compile | **PARTIAL** | Check release assets | `GitHub API releases/latest` | x86_64 macOS asset ships | tag=v0.2.6 assets=8 ['herdr-rtui-v0.2.6-aarch64-apple-darwin.tar.gz', 'herdr-rtui-v0.2.6-aarch64-linux-android.tar.gz', 'herdr-rtui-v0.2.6-aarch64-unknown-linux-musl.tar.gz', 'herdr-rtui-v0.2.6-x86_64-apple-darwin.tar.gz', 'herdr-rtui-v0.2.6-x86_64-pc-windows-msvc.zip', 'herdr-rtui-v0.2.6-x86_64-unknown-linux-gnu.tar.gz', 'herdr-rtui-v0.2.6-x86_64-unknown-linux-musl.tar.gz', 'SHA256SUMS.txt'] ; never run in CI/here | `assets/issue-review/release-latest.json` |
| 25 | npm package | **PARTIAL** | Registry latest + real npx run | `GET registry; npx -y herdr-rtui@0.2.6 --version` | 0.2.6 live, npx prints version | HTTP 200 version=0.2.6; rc=0 hangelog: https://github.com/npm/cli/releases/tag/v12.2.3
npm notice To update run: npm install -g npm@12.2.3
npm notice; trusted publishing pending | `assets/issue-review/npx-version.txt` |
| 28 | Squash workflow | **PARTIAL** | Check AGENTS.md + PR history pattern | `read AGENTS.md` | squash/small PR documented | documented; repo settings not publicly verifiable | `AGENTS.md` |
| 30 | Demo/cannot switch pane | **PARTIAL** | Demo snapshot reason + PTY click/type + live check | `--snapshot --demo; PTY click; live --check` | demo labelled w/ reason, focus works, live connects | demo rc=0 len=3029; click len=18373; live rc=0 | `assets/issue-review/pty-click.txt` |
| 31 | README page links | **PASS** | Grep README links/status, fetch pages | `grep README; GET project page` | try+gallery links, current status | try+gallery+v0.2.6 in README; HTTP 200 len=5508 | `assets/issue-review/web-page.html` |
| 32 | Function review | **PARTIAL** | This real-run review supersedes v0.2.0 audit | `this harness` | every function re-checked | done here; old doc stale | `docs/issue-test-steps.md` |
| 33 | Auto-launch hc | **PASS** | No server -> PTY rtui --hc-path hc, type echo, hc ls | `rtui --no-config --hc-path <hc> (PTY)` | hc auto-launches, shell terminal, typing works | hc ls rc=0 NAME   AGENT  WHERE       STATUS
○ t1  shell  sh     herdr-rtui  running | `assets/issue-review/live-autolaunch.txt` |
| 34 | config.example --check | **PASS** | --check --config config.example.json | `as left` | exit 0 | rc=0 | `assets/issue-review/config-example.txt` |
| 35 | Broken-pipe panic | **PASS** | --check \| head, check PIPESTATUS | `--check --demo \| head -3` | exit 0, no panic | PIPESTATUS=0 | `assets/issue-review/broken-pipe.txt` |
| 36 | Config errors exit nonzero | **PASS** | --check with malformed config | `--check --config bad.json` | exit nonzero | rc=1 | `assets/issue-review/config-bad.txt` |
| 37 | Docs npm not published | **PASS** | Grep stale npm wording in docs/pages | `grep coming soon/not yet published/尚未發布` | no stale wording, npx first | hits=[] | `docs/user-guide.md` |
| 38 | Report-issue mod+CLI | **PASS** | --report-issue + snapshot mod expanded | `--report-issue --no-config` | diagnostics + prefilled URL, no secrets | rc=0 len=1909 | `assets/issue-review/cli-report_issue.txt` |
| 43 | Report-issue e2e test issue | **PASS** | --report-issue output vs issue #43 exists open | `--report-issue; GitHub API issues` | real test issue fired, awaiting Shawn close | rc=0 len=1909 | `assets/issue-review/cli-report_issue.txt` |
| 44 | Cast per PR | **PARTIAL** | Run scripts/record-cast.py | `python3 scripts/record-cast.py` | cast recorded, reviewed | cast ok; script has no mouse/input/resize, public links rare | `assets/issue-review/record-cast.cast` |
| 45 | Upstream alignment | **PARTIAL** | Check alignment doc + api/*.d.ts | `ls docs/upstream-alignment.md api/` | doc + alignment steps done | docs/upstream-alignment.md ; api/*.d.ts etc still undone | `docs/upstream-alignment.md` |
| 47 | EN/繁體中文 README+page | **PASS** | Grep zh docs, fetch zh page | `GET index.zh-TW.html; grep 尚未發布` | zh page 200, npm synced | HTTP 200 len=5162; README.zh-TW exists; hits=[] | `assets/issue-review/web-zhpage.html` |
| 49 | Report layout+button | **PARTIAL** | Snapshot layout-report-issue expanded (button not clicked this run) | `--snapshot --mod mods/layout-report-issue/mod.js` | button renders; click copies/opens | rc=0 ; click not re-tested this run | `assets/issue-review/modx-layout-report-issue.txt` |
| 51 | Release v0.2.1 before npm | **PASS** | Registry+release now 0.2.6 supersede | `GET registry/releases` | npm live after release | HTTP 200 version=0.2.6; tag=v0.2.6 assets=8 ['herdr-rtui-v0.2.6-aarch64-apple-darwin.tar.gz', 'herdr-rtui-v0.2.6-aarch64-linux-android.tar.gz', 'herdr-rtui-v0.2.6-aarch64-unknown-linux-musl.tar.gz', 'herdr-rtui-v0.2.6-x86_64-apple-darwin.tar.gz', 'herdr-rtui-v0.2.6-x86_64-pc-windows-msvc.zip', 'herdr-rtui-v0.2.6-x86_64-unknown-linux-gnu.tar.gz', 'herdr-rtui-v0.2.6-x86_64-unknown-linux-musl.tar.gz', 'SHA256SUMS.txt'] | `assets/issue-review/npm-registry.json` |
| 54 | Review closed issues | **PARTIAL** | This real-run re-check of all closed | `this harness` | closed verified good/partial/bad | done here; partials still need follow-ups | `docs/issue-test-steps.md` |
| 55 | npm install-scripts blocked | **PARTIAL** | Real npx run (blocked-scripts scenario not reproduced) | `npx -y herdr-rtui@0.2.6 --version` | first run downloads+SHA, prints version | rc=0 hangelog: https://github.com/npm/cli/releases/tag/v12.2.3
npm notice To update run: npm install -g npm@12.2.3
npm notice | `assets/issue-review/npx-version.txt` |
| 57 | Resize one direction | **PARTIAL** | PTY drag separator right then left; resize keys | `PTY SGR drag; ] ] } { [` | both directions resize | mouse len=16101; keys len=19944 (width not asserted) | `assets/issue-review/pty-resize-mouse.txt` |
| 58 | Input inside pane | **PASS** | PTY Enter, type echo, Enter; snapshot input row | `PTY typing demo` | input row in terminal pane, echo shown | status=0 len=18625 | `assets/issue-review/pty-typing.txt` |
| 59 | Mouse switch focus | **PASS** | PTY click terminal pane then type | `PTY SGR click (60,20) + type` | click focuses, typing lands | len=18373 | `assets/issue-review/pty-click.txt` |
| 60 | Selection over pane | **PASS** | PTY drag across pane, OSC52 payload | `PTY drag (30,15)->(70,18)` | copy clamped, OSC52 emitted | osc52=True ; Shawn-verified closed | `assets/issue-review/pty-drag-copy.txt` |
| 62 | npm mod path not found | **PASS** | Clean cwd/HOME snapshot (embedded mod) + npx | `--snapshot --demo in empty dir; npx --version` | mod resolves, no not-found | rc=0; rc=0 hangelog: https://github.com/npm/cli/releases/tag/v12.2.3
npm notice To update run: npm install -g npm@12.2.3
npm notice | `assets/issue-review/clean-cwd.txt` |
| 63 | Try webpage unkernel | **PARTIAL** | Fetch try.html (JSPI real-binary boot not re-run here) | `GET try.html` | page 200, instant demo, real binary boots in JSPI browser | HTTP 200 len=8089 ; boot not re-verified this run | `assets/issue-review/web-try.html` |
| 66 | Docs try link/status/npx | **PASS** | Grep README, fetch page | `grep try.html README; GET /` | try link, v0.2.6, npx first | try+gallery+v0.2.6 in README; HTTP 200 len=5508 | `assets/issue-review/web-page.html` |
| 68 | Input wrong pane | **PASS** | Demo+live snapshot single terminal pane; PTY click/type | `--snapshot; PTY click/type` | one terminal pane, click-to-type | rc=0 len=3029; len=18373 | `assets/issue-review/cli-snapshot_demo.png` |
| 70 | Mod panel one line | **PASS** | Demo snapshot strip line; }/{ keys PTY | `--snapshot --demo; PTY } {` | one-line strip summary, expand/shrink | 25/25 mods; strip nonblank 25/25; keys len=19944 | `assets/issue-review/mod-example.txt` |
| 71 | Machine actions | **FAIL** | Live check machines display; look for exec/run-on/invite UI+binding | `live --check; hc machine ls` | selectable machines, exec/run-on, invite | hc machine ls rc=0 {"machines":[]} ; display-only, no actions/binding | `assets/issue-review/live-machines.txt` |
| 73 | Review+fix plan | **PARTIAL** | This real-run review + plan doc | `this harness` | plan executed, P0s fixed | P0 bad fixed v0.2.6; #74/#75/#71 remain | `docs/review-fix-plan.md` |
| 74 | OpenCode read/status/blank | **PARTIAL** | Live hc+OpenCode 1.19.6, prompt, snapshot | `hc run opencode; hc send prompt; rtui --snapshot` | pane reads, status working/blocked/idle shown | start oc 1.19.6 ls has opencode=True; read EAGAIN/read-failed in snapshot=False; prompt EAGAIN=False status_words=[] — no EAGAIN this run, but status only truncated 'live', no working/blocked/idle | `assets/issue-review/live-opencode-prompt.txt` |
| 75 | Mod install | **FAIL** | Copy shipped mod.js mod to rtui home, default snapshot; try install-mod cmd | `cp -r mods/example-clock ~/.config/herdr-rtui/mods/; --snapshot; herdr-rtui install-mod x` | installed mod becomes default; install command exists | default check mentions=True snapshot default clock=False; named rc=0; install-cmd rc=2 unknown argument: install-mod | `assets/issue-review/mod-install.txt` |

## How to re-run

```sh
cargo build --workspace && cargo test --workspace
./target/debug/herdr-rtui --snapshot --demo --no-config
./target/debug/herdr-rtui --snapshot --demo --no-config --mod mods/<name>/mod.js
./target/debug/herdr-rtui --check --demo --no-config
python3 scripts/record-cast.py   # cast evidence, do not commit
# live: isolated HOME/XDG_RUNTIME_DIR/HC_SESSION, upstream hc, then
./target/debug/herdr-rtui --check --no-config && ./target/debug/herdr-rtui --snapshot --no-config
```

Screenshots: `assets/issue-review/cli-snapshot_demo.png`, `live-snapshot2.png`, `live-opencode-prompt.png`, `mod-example.png`, `modx-report-issue.png`, `modx-layout-herdr.png`, `mod-install-named.png`.

