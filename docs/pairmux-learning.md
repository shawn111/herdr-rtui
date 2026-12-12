# Learning from pairmux

[pairmux](https://github.com/treeleaves30760/pairmux) is a public
project by a colleague and good friend of this project's author.
We studied its public README and documentation
([docs](https://pairmux-docs.treeleaves30760.com/),
[PyPI](https://pypi.org/project/pairmux/)) for ideas herdr-rtui can
adopt. This note is our own summary and plan — no pairmux code,
text, or assets are copied here.

**License check (2026-12-12):** pairmux is released under the
**MIT License** (stated in its README and repository metadata).
MIT would permit reuse with attribution, but we are not reusing
code: herdr-rtui is Apache-2.0 and stays that way, and every idea
below would be implemented from scratch against herdr-core's own
RPC surface. If that ever changes, the MIT notice must travel
with the borrowed code.

**Credit status: done.** pairmux is credited in README.md
(inspiration/credits, with link to this note), in
docs/user-guide.md Credits, and in AGENTS.md's credit list.
Nothing below is implemented yet: items 1–9 are **proposals**,
not shipped features and not commitments — each needs its own
issue, small PR, self-review/verify-real evidence, and
`ready-to-review` before it can be claimed. Where this note
says "herdr-rtui today", that is the 2026-12-12 state; re-check
against the user guide before filing.

## What pairmux does (in our words)

pairmux gives AI coding agents real, persistent terminals instead
of one-shot exec calls. An agent opens a named terminal, runs a
command in it, and the call blocks until something meaningful
happens — the command finished (with exit code), a recognized
prompt appeared, or a timeout passed without killing anything.
Shell state (activated venvs, exports, cwd) persists between
commands because it is one live shell. A human can watch the same
terminal, attach to it, take over mid-command, and hand it back;
when an agent hits a password or judgment prompt it must not
answer, it waits for a human instead of guessing, and the human
can leave a short note saying what they did. Replies are
machine-readable envelopes with a status and suggested next
steps. It ships an embedded agent skill that teaches agents this
loop, installable into many agent tools, plus an MCP server, a
`doctor` environment probe, and a watch dashboard showing which
terminals need a human.

## Ideas worth adopting in herdr-rtui (proposals, none shipped)

Ordered by fit with what herdr-rtui already is — a human-facing
TUI over herdr-core, not an agent CLI. Each item says what we
have today and the smallest honest step.

### 1. Takeover / hand-back as a first-class state

- **pairmux:** watch → attach → take over → note → hand back is
  the core loop; the note is the explicit "control returned"
  signal, and waiting ends when the human answers.
- **herdr-rtui today:** a human can click a terminal and type,
  but there is no notion of *who holds* a terminal, and an agent
  watching via hc gets no signal that a human stepped in or
  finished.
- **Adopt:** an explicit per-terminal holder state in the
  sidebar/status bar (`agent`, `you`, `free`), a "take over"
  action that focuses and marks the pane, and a "hand back"
  action that optionally records a one-line note (shown in the
  pane and, if hc gains a notes RPC, sent there). Never route a
  secret through the note field — label it non-secret in the UI.

### 2. Awaiting-input recognition, never auto-answer

- **pairmux:** after a short output-quiet period it recognizes
  confirmation, password, pager, and REPL prompts, reports
  `awaiting-input`, and for secret-shaped prompts never suggests
  sending an answer.
- **herdr-rtui today:** agent status (working/blocked/idle) is
  barely surfaced; a terminal stuck at a password prompt looks
  like any other.
- **Adopt:** classify the last output lines of each terminal
  (confirmation / secret / pager / REPL / plain prompt) and show
  it in the sidebar with a clear "needs you" marker, sorted
  first. Secret-shaped prompts get a "take over to answer"
  hint, never a suggested answer. Heuristic, labelled as such.

### 3. Actionable outcomes instead of raw screen scrapes

- **pairmux:** a run returns status, exit code, duration, shaped
  output, and ordered next steps in a versioned JSON envelope;
  timeouts report `running` and kill nothing.
- **herdr-rtui today:** `terminal.read` polling shows text;
  sending a line gives no completion signal, exit code, or
  duration.
- **Adopt:** where hc exposes command lifecycle, surface
  done/running/awaiting-input + exit code + elapsed time in the
  pane title/status. For mods, expose the same shape through the
  host bindings so a mod can wait on an event instead of polling
  text. Timeouts must never kill the command.

### 4. Persistent terminal identity and history

- **pairmux:** named terminals keep shell state across commands
  and clients; journals retain full output, with bounded routine
  reads and explicit selectors for full history.
- **herdr-rtui today:** terminals persist in hc, but rtui tabs
  are session-local, names are ad hoc, and history is whatever
  `terminal.read` returns.
- **Adopt:** stable human names for terminals/tabs (rename,
  shown everywhere), restore tab layout across rtui restarts,
  and a bounded "recent output" view with an explicit "show
  full history" path instead of dumping everything.

### 5. One writer, lock-free readers

- **pairmux:** only one `run` writer per terminal; a conflicting
  run fails busy, while reads never take the lock.
- **herdr-rtui today:** human typing, mod actions, and agent
  sends can interleave into the same pane with no ownership.
- **Adopt:** the holder state from (1) doubles as the writer
  lock in the UI: when a human holds a terminal, mod/agent sends
  to it are refused with a visible reason; reading stays free.

### 6. Teach the agent: embedded skill, many targets

- **pairmux:** one canonical embedded `SKILL.md`, installed
  offline from the running binary into many agent tools
  (`skill install --target all`, dry-run first), teaching the
  loop and the secret-handoff rules; updates re-install the
  skill so docs and binary never drift.
- **herdr-rtui today:** `herdr-rtui --skill` prints one skill;
  installing it into agent tools is manual.
- **Adopt:** `herdr-rtui skill install [--target <tool>|all]
  [--dry-run]` writing the embedded skill (plus the convert-mod
  skill) to the usual per-tool skill directories, offline, from
  the binary, with the plan shown before writing. Keep the
  skill's safety rules (never answer secret prompts, hand back
  with a note) in sync with (1) and (2).

### 7. Doctor: probe the environment, actionable report

- **pairmux:** `doctor` checks backend, state dir, live shell
  probe, and notifier, printing ✓/✗ lines with fixes.
- **herdr-rtui today:** `--check` reports config and socket
  candidates, but does not probe a live shell or explain tiers.
- **Adopt:** extend `--check` (or add `--doctor`) with a live
  probe on an isolated hc session: socket reachable, shell
  starts, send/read round-trip, events flowing — each line
  pass/fail with the next step. Explicit socket that does not
  answer stays a failure, never a demo pass.

### 8. Watch dashboard: which terminal needs me?

- **pairmux:** `watch` lists every terminal with status, lock
  holder, current command, and last activity; awaiting-input
  rows are flagged.
- **herdr-rtui today:** the sidebar lists terminals and
  machines, display-only, no activity or holder.
- **Adopt:** sidebar rows gain status/holder/last-activity and
  a needs-you flag; a full-screen watch layout (a mod) sorts
  awaiting-input first. This is also the natural home for the
  machine actions already planned.

### 9. Skill eval: prove the teaching works

- **pairmux:** the skill is treated as a product surface —
  canonical text, versioned with the binary, installed
  deterministically.
- **herdr-rtui today:** skills are prose; nothing checks an
  agent following them reaches a working result.
- **Adopt:** a small eval harness for our skills: scripted
  scenarios (open terminal, run, recognize awaiting-input, hand
  off, hand back with note) run against a fake/real hc, scored
  pass/fail, run in CI like the mod snapshots. A skill change
  that breaks the loop fails the build.

## What we will not copy

- No pairmux code, skill text, prompt patterns, or assets —
  ideas only, reimplemented against hc. (MIT would allow more
  with attribution; we choose not to need it.)
- Not its CLI shape: herdr-rtui is the human's TUI; agent-facing
  blocking calls belong to hc or a future small companion CLI,
  not bolted onto the TUI binary.
- Not silent automation of credentials: the whole point of the
  handoff design is that a human answers secret prompts in the
  live pane.

## Suggested order

1. Awaiting-input classification + needs-you sidebar (2, 8).
2. Holder state, take over / hand back + note (1, 5).
3. Doctor live probe (7).
4. Skill install targets + skill eval scenarios (6, 9).
5. Names/history persistence (4), outcome envelope for mods (3).

Each step follows the usual flow: issue first, small PR,
self-review + verify-real evidence, ready-to-review for a human
to verify. Thank you to pairmux's author — a colleague and good
friend — for building in the open; this list exists because the
design is worth learning from.
