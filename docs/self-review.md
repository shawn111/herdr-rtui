# Self-review & fix flow

Why this exists: herdr-rtui kept shipping things that were "good for
demo" but did not make sense on a real run — demo data presented where
a real `hc` was expected, a blank one-line mod strip, sidebar text cut
mid-word, stale version/count claims in docs, closed issues that were
only partially fixed. Unit tests passed through all of it. The missing
step was a **real run, looked at with fresh eyes, before calling it
done**. This flow makes that step mechanical and repeatable.

## The loop

Run it on every PR, before every release, and after any live bug
report (a live bug means the loop missed something — add a check).

```sh
sh scripts/verify-real.sh                     # anti-fake hard gate
python3 scripts/self-review.py --build        # real run + nonsense checks
python3 scripts/self-review.py --json         # machine-readable
```

`verify-real.sh` gates what self-review alone didn't: stub markers
in production code, both test suites (QuickJS and no-QuickJS),
`HC_SOCKET=<missing> --check` failing nonzero instead of passing on
demo data, a labelled demo snapshot, then self-review itself. After
the gate, do the critic pass (AGENTS.md): evidence per claim, an
explicit `UNVERIFIED:` list for anything not run, and a
self-critique naming what could still be nonsense.

1. **Real run.** The script runs the actual binary: `--version`,
   `--help`, unknown flag, `--check --demo`, `--snapshot --demo`, and
   `--snapshot` for **every mod**. Snapshots land in the printed
   output dir — open them, don't just read the summary.
2. **Read the frame like a user.** Screenshot/snapshot first: does the
   default screen make sense? Is the main pane the biggest thing? Is
   anything blank, cut off, or labelled wrong? Then the cast.
3. **Fix or file.** Every `FAIL` blocks the PR. Every `WARN` is either
   fixed in the PR, filed as its own issue (linked in the PR), or
   explicitly accepted in the PR's Limits section with a reason.
   Silently ignoring a WARN is how the nonsense accumulated.
4. **Add the check.** If a human found it and the script didn't, the
   fix PR also adds a script check so it can never regress silently.
5. **Evidence.** PR body carries: self-review output (pass/warn/fail
   counts), snapshot/screenshot, cast link. Issue gets how/why +
   `ready-to-review`; a human verifies and closes. Never self-close.

## What the script checks

| Check | Nonsense it catches |
|---|---|
| `cli/version`, `cli/help`, `cli/unknown-flag` | binary disagrees with Cargo.toml; broken CLI surface |
| `demo/labelled` | demo/fake data not labelled as demo |
| `demo/try-page` | try page claims REAL but spawns `--demo` (or still demo data) |
| `frame/truncation` | text cut mid-word against a border, no ellipsis |
| `frame/blank-pane` | default frame mostly blank rows |
| `frame/ps1-prompt` | input row placeholder instead of shell PS1 ($/#) |
| `strip/non-blank` | one-line mod strip renders blank |
| `check/exit`, `check/numbering` | `--check` fails; next-steps numbered 1,1,2,… |
| `mods/snapshot` | any mod fails to snapshot or has a blank strip |
| `docs/version-sync`, `docs/status[*]` | Cargo/npm/README/zh/guide version drift |
| `docs/stale-claims` | "coming soon" after launch, old version/count claims |
| `docs/local-links` | broken local links in README/docs/Pages |
| `gallery/previews` | mod without preview, orphan preview |

`FAIL` = objectively broken (exit 1). `WARN` = looks wrong to a
human; judgment required, recorded either way.

## Beyond the script (still required)

The script cannot judge everything. Before ready-to-review:

- **Live hc, not demo**, for anything claiming real-terminal
  behaviour (`scripts/test-real-hc.sh`); demo proof is not release
  proof.
- **First-run path**: clean HOME/cwd, the documented install command,
  click/type/resize with the mouse — the exact path a new user hits.
- **Closed-issue honesty**: "closed" ≠ "good". Re-verify with a real
  run + snapshot + written test steps (`docs/issue-test-steps.md`);
  partial = reopen or file the remainder.
- **Cast review**: watch it; anything odd found while recording gets
  its own issue with cast link + timestamp.

## Current known nonsense (first run, v0.2.7)

Found by the script's first real run; fix or accept explicitly:

- Sidebar terminal rows truncate mid-word against the border
  (`t1 claude working (│`, `t3 shell idle (demo│`) — needs ellipsis.
- Default demo frame is 19/26 blank interior rows — main pane mostly
  empty at 100×30.
- `--check` next-steps numbering is `1, 1, 2, 3, 4`.
- README history line still says "grew to v0.2.0" (now v0.2.7).
