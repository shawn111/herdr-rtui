<!-- One small, meaningful PR per issue. Squash merge: one PR = one commit on main. -->

## Why

<!-- The problem / user need. Link the issue: refs #N -->

## What changed

<!-- Short list of the change. No unrelated bundling. -->

## Evidence

- [ ] Verify-real gate: `sh scripts/verify-real.sh` (stubs, tests,
      no-QuickJS, missing-hc check, snapshot, self-review)
- [ ] Tests: `cargo test --workspace` (count: ___ passed)
- [ ] Critic pass: evidence per claim; `UNVERIFIED:` list for
      anything not run; self-critique (what could still be nonsense)
- [ ] Self-review: `python3 scripts/self-review.py --build`
      (pass/warn/fail: ___/___/___; every WARN fixed, filed, or
      accepted in Limits below — see docs/self-review.md)
- [ ] Snapshot: `--snapshot --demo` checked / CI snapshot artifact reviewed
- [ ] Asciinema cast: CI `herdr-rtui-cast` artifact from this PR
      (link the run, or an asciinema.org upload of the cast):
      <!-- cast link / artifact: -->
- [ ] Cast reviewed; any new issue found while recording filed and linked:
- [ ] Docs updated where behavior changed (user guide / README / CHANGELOG)
- [ ] Public text is generic (no private/company/machine details)

## Limits

<!-- What this does not do, demo-only or unverified parts. "None" if none. -->
