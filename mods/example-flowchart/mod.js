// example-flowchart — flowchart in cells: box-drawing arrows,
// a decision diamond, live agent counts per stage, clickable
// nodes (named actions) with a detail panel, hotkeys to cycle.
//
// Adapt it: edit NODES (id, label, status = which agents()
// status counts into the node, detail text) and EDGES
// (from, to, label). flowRow([ids...]) renders a left-to-right
// chain, taking each arrow label from the matching edge; nodes
// not in a row (the "needs you" branch) render wherever you
// place nodeButton(node). Counts/colors come from agents() +
// theme(), so the chart is live in a real session and shows
// demo counts under --demo.
//
// Click a node, or prefix+] / prefix+[ to cycle (prefix is
// ctrl+b by default).
// Run: cargo run -p herdr-rtui -- --mod mods/example-flowchart/mod.js
import { agents, action, source, live, theme } from "herdr";
import { v_flex, h_flex, div, text, paragraph, button } from "ratatui-shell";

// --- the chart, as data -------------------------------------
// status: agents() status counted into this node (null = static).
const NODES = [
  { id: "prompt",  label: "Prompt",    status: "idle",
    detail: "A task lands. Idle agents are queued here, waiting for a prompt." },
  { id: "working", label: "Working",   status: "working",
    detail: "Agent is running: reading, editing, testing. Watch the pane, not the clock." },
  { id: "blocked", label: "◆ Blocked?", status: "blocked", diamond: true,
    detail: "Decision: is the agent stuck on a question, a permission, or a failing check?" },
  { id: "needs",   label: "Needs you", status: "blocked",
    detail: "Yes-branch: a human answers, then the loop goes back to Working." },
  { id: "done",    label: "Done",      status: "done",
    detail: "No-branch: the agent finished its turn and reported back." },
  { id: "review",  label: "Review",    status: "done",
    detail: "Read the diff / report. How and why, with evidence, before it ships." },
  { id: "ship",    label: "Ship",      status: null,
    detail: "Merge / release. Then the next prompt starts the loop again." },
  // Second, static chart: the release pipeline.
  { id: "commit",  label: "commit",    status: null,
    detail: "Push to main. Every mod is snapshotted in CI, so a broken mod fails here." },
  { id: "ci",      label: "CI test/snapshot", status: null,
    detail: "Unit tests on Linux/macOS/Windows + a --snapshot frame of every mod." },
  { id: "tag",     label: "tag",       status: null,
    detail: "A v* tag (or manual dispatch) starts the release workflow." },
  { id: "assets",  label: "release assets", status: null,
    detail: "Per-OS archives + SHA256SUMS.txt published on the GitHub Release." },
];
const EDGES = [
  { from: "prompt", to: "working" },
  { from: "working", to: "blocked" },
  { from: "blocked", to: "done", label: "no" },
  { from: "blocked", to: "needs", label: "yes" },
  { from: "needs", to: "working", label: "loop" },
  { from: "done", to: "review" },
  { from: "review", to: "ship" },
  { from: "commit", to: "ci" },
  { from: "ci", to: "tag" },
  { from: "tag", to: "assets" },
];
const byId = Object.fromEntries(NODES.map((n) => [n.id, n]));
const edgeLabel = (from, to) =>
  (EDGES.find((e) => e.from === from && e.to === to) || {}).label || "";

// --- selection: click a node, or cycle with hotkeys ---------
let selected = "working";
const cycle = (step) => {
  const i = NODES.findIndex((n) => n.id === selected);
  selected = NODES[(i + step + NODES.length) % NODES.length].id;
};
action("flowchart_next", () => cycle(1));
action("flowchart_prev", () => cycle(-1));
for (const n of NODES) action("flowchart_select:" + n.id, () => { selected = n.id; });
export const hotkeys = {
  "prefix+]": "flowchart_next",
  "prefix+[": "flowchart_prev",
};

// --- tiny node/edge renderer --------------------------------
// A node is a button (clickable); the selected one is marked
// ">", live counts ride in the label: "Working ·1".
function nodeButton(node, rows) {
  const count = node.status
    ? rows.filter((a) => a.status === node.status).length
    : null;
  const label = (node.id === selected ? "> " : "") + node.label +
    (count === null ? "" : " ·" + count);
  return button(label, "flowchart_select:" + node.id,
    { weight: label.length + 4 });
}
// Left-to-right chain: node ──▶ node, arrow labels from EDGES
// ("──no─▶" on the decision's no-branch).
function flowRow(ids, rows) {
  const cells = [];
  ids.forEach((id, i) => {
    if (i > 0) {
      const label = edgeLabel(ids[i - 1], id);
      cells.push(text(label ? label + "─▶" : "─▶",
        { weight: label.length + 2 }));
    }
    cells.push(nodeButton(byId[id], rows));
  });
  return h_flex(cells, { gap: 0 });
}

export default function render() {
  const t = theme();
  const rows = agents();
  const count = (status) => rows.filter((a) => a.status === status).length;
  const node = byId[selected];
  const here = node.status ? rows.filter((a) => a.status === node.status) : [];
  const blocked = count("blocked");
  return v_flex([
    text("example-flowchart — agent workflow", { bold: true, fg: t.accent }),
    paragraph(
      `${rows.length} agents · ${count("working")} working · ` +
      `${blocked} blocked · ${count("idle")} idle · ${count("done")} done · ` +
      (live() ? "hc live" : source()),
      { fg: blocked ? t.blocked : t.muted, bold: blocked > 0 }),
    div([
      flowRow(["prompt", "working", "blocked"], rows),
      // yes-branch drops out of the diamond, loops back to Working.
      h_flex([
        text("", { weight: 35 }),
        text("│ yes", { fg: t.blocked, weight: 6 }),
      ], { gap: 0 }),
      h_flex([
        text("", { weight: 22 }),
        nodeButton(byId.needs, rows),
        text(" ──loop──▶ Working", { fg: t.muted, weight: 20 }),
      ], { gap: 0 }),
      h_flex([
        text("no: ", { fg: t.muted, weight: 4 }),
        nodeButton(byId.done, rows),
        text("─▶", { weight: 2 }),
        nodeButton(byId.review, rows),
        text("─▶", { weight: 2 }),
        nodeButton(byId.ship, rows),
      ], { gap: 0 }),
    ], { title: " agent workflow ", padding: 1, weight: 9 }),
    div([
      paragraph(node.detail + " " + (node.status
        ? (here.length
          ? "Here now: " + here.map((a) => `${a.title} (${a.status})`).join(", ") + "."
          : "Here now: — nobody —.")
        : "(Static node, no live count.)")),
    ], { title: " " + node.label + " ", padding: 1, weight: 7 }),
    div([
      flowRow(["commit", "ci", "tag", "assets"], rows),
    ], { title: " release pipeline ", padding: 1, weight: 6 }),
    paragraph("click a node · prefix+] / prefix+[ cycles · counts follow agents() live",
      { fg: t.muted }),
  ], { gap: 1 });
}
