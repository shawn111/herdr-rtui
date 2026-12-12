// report-issue — how to file a useful bug report (issue #38).
// Shows: current version (from changelog()), live/demo status
// (source()/live()), terminal count, the new-issue URL, and
// the step-by-step: run `herdr-rtui --report-issue`, paste its
// markdown diagnostics into the issue. The host has no
// open-URL/copy API yet, so the link is shown as text to copy
// (mouse drag-select copies in the TUI) — the CLI also prints
// a prefilled issue URL you can open directly.
// Run: cargo run -p herdr-rtui -- --mod mods/report-issue/mod.js
import { source, live, terminals, changelog, action } from "herdr";
import { v_flex, h_flex, div, text, paragraph, button, list } from "ratatui-shell";

const ISSUES_NEW = "https://github.com/shawn111/herdr-rtui/issues/new";

let showPrivacy = false;
action("report_toggle_privacy", () => { showPrivacy = !showPrivacy; });

function version() {
  const entries = changelog();
  const current = entries.find((e) => e.current) || entries[0];
  return current ? current.version : "unknown";
}

export default () => v_flex([
  text("Report an issue", { bold: true }),
  div([
    text("version:   herdr-rtui " + version()),
    text("status:    " + (live() ? "hc connected (real terminals)" : "demo (no live hc)")),
    text("source:    " + source()),
    text("terminals: " + terminals().length),
  ], { title: " this session ", padding: 0, weight: 3 }),
  div([
    paragraph("1. Run:  herdr-rtui --report-issue"),
    paragraph("2. It prints markdown diagnostics plus a prefilled"),
    paragraph("   issue URL. Open that URL, or paste the markdown"),
    paragraph("   into a new issue:"),
    text(ISSUES_NEW, { bold: true }),
    paragraph("3. Add: what you did, what you expected, what happened."),
    paragraph("   A --snapshot frame helps for layout bugs."),
  ], { title: " steps ", padding: 0, weight: 5 }),
  h_flex([
    button(showPrivacy ? "Hide privacy note" : "What is collected?", "report_toggle_privacy"),
  ], { gap: 1 }),
  showPrivacy
    ? paragraph("Diagnostics contain only: version, OS/arch, hc " +
        "connected-or-demo reason, socket candidates tried, " +
        "config summary, mod path, terminal count. No terminal " +
        "contents, no environment variables, no secrets. " +
        "Review before posting — you paste it yourself.")
    : paragraph("Nothing is sent automatically. You review and " +
        "paste the report yourself."),
], { gap: 1 });
