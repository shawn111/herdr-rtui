// changelog — in-app changelog viewer.
// Shows: herdr.changelog() (the embedded CHANGELOG.md, parsed
// by the host into [{version, date, body, lines, sections,
// current}]), version buttons, named mod actions
// (herdr.action) dispatched by clicks and mod hotkeys, and
// markdown-ish notes rendered in cells (headings, bullets,
// quotes; **bold** / `code` markers stripped).
// Click a version, or prefix+] / prefix+[ for next / previous
// (prefix is ctrl+b by default). The running version is
// marked "(current)".
// Run: cargo run -p herdr-rtui -- --mod mods/changelog/mod.js
// Plain text: herdr-rtui --changelog
import { changelog, action, theme } from "herdr";
import { v_flex, h_flex, div, text, paragraph, button } from "ratatui-shell";

const entries = changelog();
let selected = 0; // newest first (Unreleased when present)

const clamp = () => {
  selected = Math.max(0, Math.min(selected, entries.length - 1));
};
action("changelog_next", () => { selected++; clamp(); });
action("changelog_prev", () => { selected--; clamp(); });
entries.forEach((_entry, i) => {
  action("changelog_select:" + i, () => { selected = i; });
});

export const hotkeys = {
  "prefix+]": "changelog_next",
  "prefix+[": "changelog_prev",
};

// Markdown-ish -> cell text: join wrapped lines into logical
// blocks, then let paragraph() wrap to the panel width.
function renderNotes(entry) {
  const blocks = [];
  let current = null;
  const flush = () => { if (current) blocks.push(current); current = null; };
  for (const raw of entry.lines) {
    const line = raw.replace(/\*\*([^*]+)\*\*/g, "$1").replace(/`([^`]+)`/g, "$1");
    const heading = line.match(/^###\s+(.*)$/);
    const bullet = line.match(/^-\s+(.*)$/);
    const quote = line.match(/^>\s?(.*)$/);
    if (heading) {
      flush();
      blocks.push("== " + heading[1] + " ==");
    } else if (bullet) {
      flush();
      current = "• " + bullet[1];
    } else if (quote) {
      if (current && current.startsWith("│ ")) current += " " + quote[1];
      else { flush(); current = "│ " + quote[1]; }
    } else if (line.trim() === "") {
      flush();
    } else if (current) {
      current += " " + line.trim(); // wrapped continuation
    } else {
      current = line.trim();
    }
  }
  flush();
  return blocks.join("\n");
}

export default function render() {
  clamp();
  const t = theme();
  const entry = entries[selected];
  if (!entry) return text("changelog: no entries embedded");
  const label = (e, i) =>
    (i === selected ? "> " : "") + e.version +
    (e.current ? " (current)" : "");
  // Window of version buttons around the selection: every
  // entry at once overflowed the pane and truncated each
  // label to "[ 0.2". prefix+]/[ (or next/prev) walks the rest.
  const WIN = 3;
  const start = Math.max(0, Math.min(selected - 2, entries.length - WIN));
  const shown = entries.slice(start, start + WIN);
  return v_flex([
    text("changelog", { bold: true, fg: t.accent }),
    h_flex([
      // Weight by label length so "(current)" is not truncated.
      ...shown.map((e, k) => button(label(e, start + k),
        "changelog_select:" + (start + k),
        { weight: label(e, start + k).length + 4 })),
      button("next ]", "changelog_next", { weight: 10 }),
      button("prev [", "changelog_prev", { weight: 10 }),
    ], { gap: 1 }),
    paragraph(
      "click a version or prefix+] / prefix+[ · " +
      (selected + 1) + "/" + entries.length +
      (entry.date ? " · " + entry.date : "") +
      (entry.current ? " · this build" : ""),
      { fg: t.muted }),
    div([paragraph(renderNotes(entry))], {
      title: " " + entry.title + (entry.current ? " (current) " : " "),
      padding: 1,
      weight: 24,
    }),
  ], { gap: 1 });
}
